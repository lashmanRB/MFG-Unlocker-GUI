use rune::Tx;
use std::sync::Arc;
use crate::app_core;
use crate::model::{GameEntry, ProxyOption, ReleaseInfo};
use super::state::UiState;
use super::{library, management, notes};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BulkMode {Install, Uninstall, Update}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BulkPhase {LoadingNames, Names, Confirm, Running, Done}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowStatus {Pending, Running, Ok, Failed, Skipped}

#[derive(Clone)]
pub struct BulkRow {
    pub game: GameEntry,
    pub subtitle: String,
    pub names: Vec<ProxyOption>,
    pub choice: String,
    pub status: RowStatus,
    pub message: Option<String>,
    pub outcome: String,
    pub streamline: bool,
    pinned: bool,
    undo: Option<Arc<app_core::batch::Undo>>,
}

impl BulkRow {
    pub fn skip(&mut self, reason: impl Into<String>) {
        self.status = RowStatus::Skipped;
        self.message = Some(reason.into());
    }

    fn probe(&mut self, rtx: bool) {
        if self.status != RowStatus::Pending {return;}
        let Some(exe) = self.game.exe_path.as_deref() else {self.skip("Choose the game executable first.");return};
        match app_core::deployment::inspect(&self.game,exe) {
            Err(error) => self.skip(error),
            Ok((names, report)) => {
                if report.bits == 32 || report.state.starts_with("unsupported") {
                    self.skip("Unsupported target");
                    return;
                }
                let Some(first) = names.first() else {self.skip("Every supported proxy name is taken here.");return};
                if !names.iter().any(|option| option.name == self.choice) {self.choice.clone_from(&first.name);}
                self.names = names;
                self.streamline = rtx && !report.has_frame_gen && !report.has_streamline && !report.has_streamline_folder
                    && matches!(report.state.as_str(),"scene-feed"|"scene-candidate");
            }
        }
    }

    fn run(&self, mode: BulkMode, release: Option<&ReleaseInfo>, reversing: bool) -> Result<(GameEntry,Option<Arc<app_core::batch::Undo>>),String> {
        if reversing {
            self.undo.as_ref().ok_or("No saved batch change.")?.revert()?;
            return Ok((self.game.clone(),None));
        }
        let install = if mode == BulkMode::Uninstall {None} else {
            Some((self.choice.as_str(),self.streamline,release.ok_or("Check for a mod release first.")?))
        };
        app_core::batch::run(&self.game,install).map(|(entry,undo)|(entry,Some(Arc::new(undo))))
    }
}

pub struct BulkUi {
    pub mode: BulkMode,
    pub phase: BulkPhase,
    pub rows: Vec<BulkRow>,
    pub ticket: u64,
    pub release: Option<ReleaseInfo>,
    pub reversing: bool,
    completed: Vec<BulkRow>,
}

impl BulkUi {
    pub fn can_undo(&self) -> bool {
        !self.reversing && (!self.completed.is_empty() || self.count(RowStatus::Ok)>0)
    }

    pub fn prior_count(&self) -> usize {self.completed.len()}

    pub fn count(&self, status: RowStatus) -> usize {
        self.rows.iter().filter(|r|r.status == status).count()
    }

    pub fn ready(&self) -> usize {
        if self.phase == BulkPhase::LoadingNames {return 0;}
        self.rows.iter().filter(|r|r.status == RowStatus::Pending && (self.reversing || self.mode != BulkMode::Install || r.names.iter().any(|n| n.name == r.choice))).count()
    }
}

fn make_row(s: &UiState, game: &GameEntry, mode: BulkMode) -> BulkRow {
    let mut row = BulkRow {game:game.clone(),subtitle:String::new(),names:Vec::new(),choice:String::new(),status:RowStatus::Pending,message:None,outcome:String::new(),streamline:false,pinned:s.prefs.pinned.contains(&game.id),undo:None};
    match (&game.install,mode) {
        (Some(info),BulkMode::Update) => {
            let tag=s.release.as_ref().map_or("",|r|r.tag.as_str());
            let version=info.version.as_deref().unwrap_or("Unknown");
            row.choice.clone_from(&info.dll_name);
            row.streamline=info.streamline;
            row.outcome="Updated".into();
            row.subtitle=format!("{version} to {tag} / {} / {}",info.dll_name,game.work_dir);
            if let Some(reason)=super::updates::blocker(s,game) {row.skip(reason);}
            else if !app_core::older(version,tag) || s.updates.package_error.is_some() {row.skip("Check Updates before continuing.");}
        }
        (Some(info),BulkMode::Uninstall) => {
            let action = if let Some(old) = &info.previous {
                let version = old.version.as_deref().unwrap_or("previous build");
                row.outcome = format!("Restored {version}");
                format!("Restore {version} and pin it")
            } else {
                row.outcome = "Removed".into();
                if info.bink_backup.is_some() {"Restore original video library"} else {"Remove mod"}.into()
            };
            row.subtitle = format!("{} / {action}",info.dll_name);
            if info.streamline {row.subtitle.push_str(" / Remove added runtime");}
            if info.sha256.len()!=64 {row.skip("Check proxy ownership before uninstalling.");}
        }
        (None,BulkMode::Install) => {
            row.subtitle = game.exe_path.clone().unwrap_or_default();
            row.outcome = "Installed".into();
            if let Some(info) = s.reports.get(game.app_id) {
                row.subtitle.push_str(&format!(" / {}",notes::verdict_label(&info.verdict)));
            }
            if game.exe_path.is_none() {row.skip("Choose the game executable first.");}
            else if let Some(reason) = game.exe_path.as_deref().and_then(management::warning) {row.skip(reason);}
            else if game.compat.bits==32 || game.compat.state.starts_with("unsupported") {row.skip("Unsupported target");}
            else if s.release.is_none() || s.updates.package_error.is_some() || s.release_failed && !s.release.as_ref().is_some_and(|r|r.cached_version.as_ref()==Some(&r.tag)) {
                row.skip("No verified release available. Check Updates.");
            }
        }
        _ => row.skip("The installation changed. Review the game again."),
    }
    row
}

fn begin(s: &mut UiState, ids: Vec<String>, mode: BulkMode, previous: &[BulkRow]) {
    if ids.is_empty() || s.bulk.as_ref().is_some_and(|b|b.phase==BulkPhase::Running) {return;}
    let mut rows: Vec<_> = s.games.iter().filter(|game|ids.contains(&game.id)).map(|game|make_row(s,game,mode)).collect();
    if rows.is_empty() {return;}
    for row in &mut rows {
        if let Some(old) = previous.iter().find(|r|r.game.id == row.game.id) {row.choice.clone_from(&old.choice);}
    }
    s.bulk_ticket = s.bulk_ticket.wrapping_add(1);
    let ticket = s.bulk_ticket;
    let phase = if mode == BulkMode::Install {BulkPhase::LoadingNames} else {BulkPhase::Confirm};
    let mut completed=Vec::new();
    if !previous.is_empty() {
        if let Some(old)=s.bulk.take() {
            completed=old.completed;
            completed.extend(old.rows.into_iter().filter(|r|r.status==RowStatus::Ok));
        }
    }
    s.bulk = Some(BulkUi {mode,phase,rows:rows.clone(),ticket,release:s.release.clone(),reversing:false,completed});
    if mode != BulkMode::Install {return;}
    if s.fixture_mode {
        for row in &mut rows {
            if row.status!=RowStatus::Pending {continue;}
            row.names = s.proxy_options.iter().filter(|p|p.state!="ours").cloned().collect();
            if row.choice.is_empty() {row.choice = row.names.first().map_or_else(String::new,|p|p.name.clone());}
        }
        finish_probe(s,ticket,rows);
        return;
    }
    let Some(handle) = s.handle.clone() else {return};
    let rtx = s.scan.as_ref().is_some_and(|scan|scan.gpu.max_multiplier>0);
    let task = rune::task::spawn("Read selected game folders",move || {
        for row in &mut rows {row.probe(rtx);}
        handle.update_if(move |s: &mut UiState,_: &mut Tx|finish_probe(s,ticket,rows));
    });
    if let Err(e) = task {worker_failed(s,e.to_string());}
}

fn finish_probe(s: &mut UiState,ticket: u64,rows: Vec<BulkRow>) -> bool {
    let Some(batch) = s.bulk.as_mut().filter(|b|b.ticket==ticket && b.phase==BulkPhase::LoadingNames) else {return false};
    batch.rows = rows;
    batch.phase = BulkPhase::Names;
    true
}

pub fn begin_install(s: &mut UiState, ids: Vec<String>) {begin(s,ids,BulkMode::Install,&[]);}
pub fn begin_uninstall(s: &mut UiState, ids: Vec<String>) {begin(s,ids,BulkMode::Uninstall,&[]);}

pub fn update_reviewed(s: &mut UiState) {
    if busy(s) || s.bulk.is_some() || s.panel!=Some(super::state::Panel::ReviewUpdates) {return;}
    let ids = super::updates::targets(s,true).into_iter().map(|t|t.id).collect();
    begin(s,ids,BulkMode::Update,&[]);
    s.panel=Some(super::state::Panel::Updates);
    start_run(s);
}

pub fn selected_install_ids(s: &UiState) -> Vec<String> {
    s.games.iter().filter(|g|g.install.is_none() && s.selected_ids.contains(&g.id)).map(|g|g.id.clone()).collect()
}

pub fn selected_uninstall_ids(s: &UiState) -> Vec<String> {
    s.games.iter().filter(|g|g.install.is_some() && s.selected_ids.contains(&g.id)).map(|g|g.id.clone()).collect()
}

pub fn retry(s: &mut UiState) {
    let Some(batch) = s.bulk.as_ref().filter(|b|b.phase==BulkPhase::Done) else {return};
    if batch.reversing {undo(s);return;}
    let failed: Vec<_> = batch.rows.iter().filter(|r|r.status==RowStatus::Failed).cloned().collect();
    begin(s,failed.iter().map(|r|r.game.id.clone()).collect(),batch.mode,&failed);
}

pub fn undo(s: &mut UiState) {
    if busy(s) {return;}
    let Some(batch)=s.bulk.as_mut().filter(|b|b.phase==BulkPhase::Done) else {return};
    let wanted=if batch.reversing {RowStatus::Failed} else {RowStatus::Ok};
    let mut jobs=std::mem::take(&mut batch.completed);
    jobs.extend(batch.rows.iter().filter(|r|r.status==wanted).cloned());
    if jobs.is_empty() {return;}
    for row in &mut jobs {
        row.status=RowStatus::Pending;
        row.message=None;
        row.outcome="Reverted".into();
        row.subtitle=match &row.game.install {
            Some(info)=>format!("Restore {} / {}",info.version.as_deref().unwrap_or("previous build"),info.dll_name),
            None=>format!("Remove {}",row.choice),
        };
    }
    s.bulk_ticket=s.bulk_ticket.wrapping_add(1);
    batch.ticket=s.bulk_ticket;
    batch.rows=jobs;
    batch.phase=BulkPhase::Confirm;
    batch.reversing=true;
    start_run(s);
}

fn worker_failed(s: &mut UiState, error: String) {
    if let Some(batch) = &mut s.bulk {
        for row in &mut batch.rows {
            if row.status==RowStatus::Pending {row.status=RowStatus::Failed;row.message=Some(error.clone());}
        }
        batch.phase=BulkPhase::Done;
    }
}

pub fn busy(s: &UiState) -> bool {
    s.auto_update_busy || s.install_busy.is_some() || s.scanning || s.applying_exe || s.settings.saving || s.app_update_installing
}

pub fn start_run(s: &mut UiState) {
    if s.fixture_mode || busy(s) {return;}
    let Some(handle) = s.handle.clone() else {return};
    let Some(batch) = &mut s.bulk else {return};
    if !matches!(batch.phase,BulkPhase::Names|BulkPhase::Confirm) || batch.ready()==0 {return;}
    let ticket = batch.ticket;
    let mode = batch.mode;
    let reversing = batch.reversing;
    let release = batch.release.clone();
    let jobs: Vec<_> = batch.rows.iter().enumerate().filter(|(_,r)|r.status==RowStatus::Pending).map(|(i,r)|(i,r.clone())).collect();
    batch.phase = BulkPhase::Running;
    let task = rune::task::spawn("Change selected installations",move || {
        for (index, job) in jobs {
            handle.update_if(move |s: &mut UiState,tx: &mut Tx| {
                let Some(batch) = s.bulk.as_mut().filter(|b|b.ticket==ticket) else {return false};
                batch.rows[index].status = RowStatus::Running;
                tx.scroll_into_view(format!("bulk-row-{index}"));
                true
            });
            let result = job.run(mode,release.as_ref(),reversing);
            handle.update_if(move |s: &mut UiState,_: &mut Tx| {
                let Some(batch) = s.bulk.as_mut().filter(|b|b.ticket==ticket) else {return false};
                let row = &mut batch.rows[index];
                match result {
                    Ok((entry,undo)) => {
                        row.status = RowStatus::Ok;
                        row.undo=undo;
                        let pinned=if reversing {row.pinned} else {mode==BulkMode::Uninstall && entry.install.is_some()};
                        if pinned {s.prefs.pinned.insert(entry.id.clone());}
                        else {s.prefs.pinned.remove(&entry.id);}
                        s.replace_game(entry);
                    }
                    Err(error) => {row.status=RowStatus::Failed;row.message=Some(error);}
                }
                true
            });
        }
        handle.update_if(move |s: &mut UiState,tx: &mut Tx| {
            let Some(batch) = s.bulk.as_mut().filter(|b|b.ticket==ticket) else {return false};
            batch.phase = BulkPhase::Done;
            if batch.count(RowStatus::Ok)>0 {s.persist_preferences();}
            s.clear_selection();
            library::refresh(s,tx);
            tx.scroll_key_to("bulk-results",0.0);
            true
        });
    });
    if let Err(e) = task {worker_failed(s,e.to_string());}
}

pub fn close(s: &mut UiState) {
    if s.bulk.as_ref().is_some_and(|b|b.phase!=BulkPhase::Running) {s.bulk=None;}
}
