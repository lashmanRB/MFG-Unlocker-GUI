use std::cmp::Ordering;
use std::collections::{HashMap, VecDeque};
use std::time::{Duration, SystemTime};

use rune::{AppHandle, Image, ImageCache, Mods, TextEdit, Tx};

use crate::app_core;
use crate::appupdate::AppUpdate;
use crate::model::{
    AutoUpdateReport, GameEntry, ProxyOption, ReleaseInfo, ScanProgress, ScanResult,
};

use super::prefs;
use super::diagnostics_state::{self, DiagnosticsUi};
use super::bulk_state::BulkUi;
use super::settings_state::{self, SettingsUi};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoadPhase {
    Loading,
    Ready,
    Error(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RailFilter {
    All,
    Supported,
    Installed,
    Clean,
    Issues,
    SceneFeed,
    Notes,
    Attention,
    Updates,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug,serde::Serialize,serde::Deserialize)]
pub enum Sort {
    Ascending,
    Descending,
    Modded,
    Native,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkspaceTab {
    Overview,
    Settings,
    Diagnostics,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Panel {
    Discovery,
    ReviewLibrary,
    Refreshing,
    ScanResults,
    AddGame,
    Filters,
    Preferences,
    Updates,
    Hardware,
    Application,
    ReviewUpdates,
    Launch,
    Install,
    Executable,
    Compatibility,
    Components,
    Community,
    Reports,
    Files,
    SettingsFiles,
    ShortcutConflict(&'static str),
    Look(super::looks::Dialog),
    Multiplier,
    CustomFps(bool),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstallDialogMode {
    None,
    Replace,
    Restore,
    Undo,
    Installed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PendingIntent {
    Back,
    Quick,
    Select(String),
    Add,
    Rescan,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastTone {
    Ok,
    Info,
    Warn,
    Error,
}

#[derive(Clone, Debug)]
pub struct Toast {
    pub hovered: bool,
    pub id: u64,
    pub tone: ToastTone,
    pub message: String,
    pub expires: SystemTime,
}

pub struct CoverSlot {
    pub image: Option<Image>,
    pub loading: bool,
    pub failed: bool,
}

pub struct UiState {
    pub(super) marks: Option<super::motion::Marks>,
    pub(super) light: Option<super::motion::Light>,
    pub(super) reveal: super::motion::Reveal,
    pub(super) list_revision: u64,
    pub(super) list_capacity: usize,
    pub(super) list_intro: std::ops::Range<usize>,
    pub handle: Option<AppHandle<UiState>>,
    pub phase: LoadPhase,
    pub scan: Option<ScanResult>,
    pub games: Vec<GameEntry>,
    pub selected_id: Option<String>,
    pub selected_ids: Vec<String>,
    pub search: TextEdit,
    pub last_search:String,
    pub mark_anchor:Option<String>,
    pub filter: RailFilter,
    pub compatibility: RailFilter,
    pub order: Sort,
    pub marking: bool,
    pub sessions: super::sessions::History,
    pub reports:super::notes::Reports,
    pub discovery:super::discovery::Discovery,
    pub sources:super::sources::Sources,
    pub scanning: bool,
    pub adding: bool,
    pub refreshing: bool,
    pub updating_all: bool,
    pub updates:super::updates::Center,
    pub auto_update_busy: bool,
    pub release: Option<ReleaseInfo>,
    pub release_failed: bool,
    pub app_update: Option<AppUpdate>,
    pub app_update_installing: bool,
    pub app_update_error: Option<String>,
    pub auto_update_started: bool,
    pub app_check_busy: bool,
    pub scan_ticket: u64,
    pub scan_progress: Option<ScanProgress>,
    pub auto_update_ticket: u64,
    pub app_check_ticket: u64,
    pub update_progress: Option<ScanProgress>,
    pub tab: WorkspaceTab,
    pub panel: Option<Panel>,
    pub quick_fps: TextEdit,
    pub previous_mode: HashMap<String,(String,u32)>,
    pub zoom: f32,
    pub zoom_limit:f32,
    pub prefs:prefs::UiPrefs,
    pub preview:prefs::Preview,
    pub selected_exe: Option<String>,
    pub plan: super::install_panel::Plan,
    pub proxy_options: Vec<ProxyOption>,
    pub proxy_loading: bool,
    pub proxy_error: Option<String>,
    pub proxy_ticket: u64,
    pub dll_name: String,
    pub install_busy: Option<usize>,
    pub install_error: Option<String>,
    pub install_streamline: bool,
    pub install_dialog: InstallDialogMode,
    pub(super) picker: Option<super::picker::Picker>,
    pub(super) viewport: Option<(f32,f32)>,
    pub launching: bool,
    pub launch_error: Option<String>,
    pub opening: bool,
    pub applying_exe: bool,
    pub toasts: Vec<Toast>,
    pub toast_seq: u64,
    pub toast_wake: Option<SystemTime>,
    pub cover_cache: Option<ImageCache>,
    pub banners: VecDeque<(u32,super::artwork::Banner)>,
    pub art_request: Option<u32>,
    pub covers: HashMap<String, CoverSlot>,
    pub cover_lru: VecDeque<String>,
    pub fixture_mode: bool,
    pub settings: SettingsUi,
    pub diag: DiagnosticsUi,
    pub bulk: Option<BulkUi>,
    pub bulk_ticket: u64,
    pub pending_intent: Option<PendingIntent>,
}

impl UiState {
    pub fn new(handle: Option<AppHandle<UiState>>) -> Self {
        let prefs = if cfg!(test) {prefs::UiPrefs::default()} else {prefs::UiPrefs::load()};
        Self {
            handle,
            phase: LoadPhase::Loading,
            marks: None,
            light: None,
            reveal: Default::default(),
            list_revision: 0,
            list_capacity: 0,
            list_intro: 0..0,
            panel: None,
            quick_fps: TextEdit::default(),
            previous_mode: HashMap::new(),
            scan: None,
            games: Vec::new(),
            selected_id: None,
            selected_ids: Vec::new(),
            search: TextEdit::default(),
            last_search:String::new(),
            mark_anchor:None,
            filter: RailFilter::All,
            compatibility: RailFilter::All,
            order: prefs.order,
            marking: false,
            sessions: super::sessions::History::default(),
            reports:Default::default(),
            discovery:Default::default(),
            sources:Default::default(),
            scanning: false,
            adding: false,
            refreshing: false,
            updating_all: false,
            updates:Default::default(),
            auto_update_busy: false,
            release: None,
            release_failed: false,
            app_update: None,
            app_update_installing: false,
            app_update_error: None,
            auto_update_started: false,
            app_check_busy: false,
            scan_ticket: 0,
            scan_progress: None,
            auto_update_ticket: 0,
            app_check_ticket: 0,
            update_progress: None,
            tab: WorkspaceTab::Overview,
            zoom: prefs.zoom.clamp(0.75, 1.75),
            zoom_limit:1.75,
            prefs,
            preview:Default::default(),
            selected_exe: None,
            plan: Default::default(),
            proxy_options: Vec::new(),
            proxy_loading: false,
            proxy_error: None,
            proxy_ticket: 0,
            dll_name: String::new(),
            install_busy: None,
            install_error: None,
            install_streamline: false,
            install_dialog: InstallDialogMode::None,
            picker: None,
            viewport: None,
            launching: false,
            launch_error: None,
            opening: false,
            applying_exe: false,
            toasts: Vec::new(),
            toast_seq: 0,
            toast_wake: None,
            cover_cache: None,
            banners: VecDeque::new(),
            art_request: None,
            covers: HashMap::new(),
            cover_lru: VecDeque::new(),
            fixture_mode: false,
            settings: SettingsUi::default(),
            diag: DiagnosticsUi::default(),
            bulk: None,
            bulk_ticket: 0,
            pending_intent: None,
        }
    }

    pub fn selected_game(&self) -> Option<&GameEntry> {
        let id = self.selected_id.as_deref()?;
        self.games.iter().find(|game| game.id == id)
    }

    pub fn scene_runtime_recommended(&self, game: &GameEntry) -> bool {
        let rtx = self.scan.as_ref().is_some_and(|scan| scan.gpu.max_multiplier > 0);
        let probe = self.plan.probe.as_ref().unwrap_or(&game.compat);
        rtx && !probe.has_frame_gen && !probe.has_streamline && !probe.has_streamline_folder
            && matches!(probe.state.as_str(), "scene-feed" | "scene-candidate")
    }

    pub fn default_scene_runtime(&mut self) {
        self.install_streamline = self
            .selected_game()
            .is_some_and(|game| self.plan.managed(game) || ((game.install.is_none() || self.plan.target.is_some()) && self.scene_runtime_recommended(game)));
    }

    fn matches_filter(&self, game: &GameEntry, filter: RailFilter) -> bool {
        match filter {
            RailFilter::All => true,
            RailFilter::Supported => compatible(&game.compat.state),
            RailFilter::Installed => game.install.is_some(),
            RailFilter::Clean => game.install.is_none(),
            RailFilter::Issues => game.install.is_some() && self.sessions.failure(&game.id).is_some(),
            RailFilter::SceneFeed => matches!(game.compat.state.as_str(), "scene-feed" | "scene-candidate"),
            RailFilter::Notes => self.reports.get(game.app_id).is_some(),
            RailFilter::Attention => game.exe_path.is_none() || game.compat.state.starts_with("unsupported") || game.compat.has_opti_scaler
                || self.reports.get(game.app_id).is_some_and(|n| n.verdict.eq_ignore_ascii_case("broken")),
            RailFilter::Updates => self.release.as_ref().is_some_and(|r|super::updates::outdated(game,&r.tag)),
        }
    }

    pub fn visible_games(&self) -> Vec<&GameEntry> {
        self.visible_indices().into_iter().map(|index|&self.games[index]).collect()
    }

    pub(super) fn visible_indices(&self) -> Vec<usize> {
        let needle = super::library::query(&self.search.text);
        let mut visible: Vec<usize> = self
            .games
            .iter()
            .enumerate()
            .filter(|(_,game)| self.matches_filter(game,self.filter) && self.matches_filter(game,self.compatibility))
            .filter(|(_,game)| {
                if needle.is_empty() {
                    return true;
                }
                super::library::query(&game.name).contains(&needle)
                    || super::library::query(&game.install_dir).contains(&needle)
                    || super::library::query(&game.work_dir).contains(&needle)
                    || game.exe_candidates.iter().any(|e| super::library::query(&e.name).contains(&needle))
                    || game
                        .app_id
                        .is_some_and(|id| id.to_string().contains(&needle))
            })
            .map(|(index,_)|index).collect();
        visible.sort_by(|&left,&right| {
            let (a,b)=(&self.games[left],&self.games[right]);
            match self.order {
            Sort::Ascending => natural_cmp(&a.name, &b.name),
            Sort::Descending => natural_cmp(&b.name, &a.name),
            Sort::Modded => b.install.is_some().cmp(&a.install.is_some()).then_with(|| natural_cmp(&a.name,&b.name)),
            Sort::Native => game_cmp(a,b),
            }
        });
        visible
    }

    pub fn filter_count(&self, filter: RailFilter) -> usize {
        self.games
            .iter()
            .filter(|game| self.matches_filter(game,filter))
            .count()
    }

    pub fn apply_scan(&mut self, result: ScanResult) {
        let mut games = result.scan.games.clone();
        games.extend(result.manual.clone());
        games.sort_by(game_cmp);
        self.scan = Some(result);
        self.games = games;
        self.sessions.rescan = true;
        self.scan_progress = None;
        self.phase = LoadPhase::Ready;
        self.ensure_selection();
        self.reload_proxies();
        if let Some(id) = self.selected_id.clone() {
            settings_state::load_settings(self, &id);
        }
    }

    // A scan running behind a cached list must not throw away a draft or a
    // selection the user made while it was checking folders.
    pub fn apply_refresh(&mut self, result: ScanResult) {
        let selected = self.selected_id.clone();
        let old_folder = self.selected_game().map(|g|g.work_dir.clone());
        let keep_selection = selected.as_ref().is_some_and(|id| {
            result.scan.games.iter().chain(result.manual.iter()).any(|game| &game.id == id)
        });
        let mut games = result.scan.games.clone();
        games.extend(result.manual.clone());
        games.sort_by(game_cmp);
        self.scan = Some(result);
        self.games = games;
        self.sessions.rescan = true;
        self.phase = LoadPhase::Ready;
        self.scanning = false;
        self.scan_progress = None;
        if keep_selection && self.selected_game().map(|g|&g.work_dir)==old_folder.as_ref() {
            return;
        }
        self.ensure_selection();
        self.sync_selected_exe();
        self.reload_proxies();
        if let Some(id) = self.selected_id.clone() {
            settings_state::load_settings(self, &id);
        }
    }

    pub fn ensure_selection(&mut self) {
        if let Some(id) = &self.selected_id {
            if self.games.iter().any(|game| &game.id == id) {
                return;
            }
        }
        self.selected_id = self.games.first().map(|game| game.id.clone());
        self.selected_ids = self.selected_id.iter().cloned().collect();
        self.sync_selected_exe();
        self.default_scene_runtime();
    }

    pub fn select_game(&mut self, id: &str) {
        if self.settings.saving {return;}
        if self.selected_id.as_deref() == Some(id) {
            self.selected_ids = vec![id.to_string()];
            return;
        }
        self.selected_id = Some(id.to_string());
        self.selected_ids = vec![id.to_string()];
        self.sync_selected_exe();
        self.default_scene_runtime();
        self.dll_name = self
            .selected_game()
            .and_then(|game| game.install.as_ref())
            .map(|install| install.dll_name.clone())
            .unwrap_or_default();
        self.install_error = None;
        self.install_dialog = InstallDialogMode::None;
        self.picker = None;
        self.reload_proxies();
        settings_state::load_settings(self, id);
        self.tab = WorkspaceTab::Overview;
    }

    pub fn toggle_selected(&mut self, id: &str) {
        if let Some(index) = self.selected_ids.iter().position(|entry| entry == id) {
            self.selected_ids.remove(index);
        } else {
            self.selected_ids.push(id.to_string());
        }
    }

    pub fn select_with_mods(&mut self, id: &str, mods: Mods) {
        let additive=mods.ctrl || mods.cmd;
        if !self.marking && !additive && !mods.shift {
            self.mark_anchor=Some(id.to_owned());
            self.request_select_game(id);
            return;
        }
        self.marking=true;
        if mods.shift {
            let visible=self.visible_games();
            let from=self.mark_anchor.as_ref().or(self.selected_id.as_ref());
            let anchor=visible.iter().position(|g|Some(&g.id)==from).unwrap_or_default();
            let Some(target)=visible.iter().position(|g|g.id==id) else {return};
            let range:Vec<_>=visible[anchor.min(target)..=anchor.max(target)].iter().map(|g|g.id.clone()).collect();
            if !additive {self.selected_ids.clear();}
            for entry in range {if !self.selected_ids.contains(&entry) {self.selected_ids.push(entry);}}
        } else {
            self.mark_anchor=Some(id.to_owned());
            self.toggle_selected(id);
        }
    }

    pub fn request_select_game(&mut self, id: &str) {
        if self.settings.saving {return;}
        self.settings.sync_form_from_buffers();
        if self.selected_id.as_deref() == Some(id) {
            self.selected_ids = vec![id.to_string()];
            return;
        }
        if self.settings.dirty() || self.settings.editor.guide.is_some() {
            self.pending_intent = Some(PendingIntent::Select(id.to_string()));
            return;
        }
        super::library::choose(self,id);
    }

    pub fn clear_selection(&mut self) {
        self.marking = false;
        self.mark_anchor=None;
        self.selected_ids = self.selected_id.iter().cloned().collect();
    }

    pub fn sync_selected_exe(&mut self) {
        self.plan.clear();
        self.selected_exe = self
            .selected_game()
            .map(|game| game.exe_path.clone().or_else(|| game.exe_candidates.first().map(|exe| exe.path.clone())))
            .unwrap_or(None);
    }

    pub fn replace_game(&mut self, entry: GameEntry) {
        self.sessions.rescan = true;
        let moved=self.selected_game().is_some_and(|game|game.work_dir!=entry.work_dir);
        let was_selected = self.selected_id.as_deref() == Some(entry.id.as_str());
        if let Some(existing) = self.games.iter_mut().find(|game| game.id == entry.id) {
            *existing = entry.clone();
        } else {
            self.games.push(entry.clone());
        }
        if let Some(result) = &mut self.scan {
            for game in &mut result.scan.games {
                if game.id == entry.id {
                    *game = entry.clone();
                }
            }
            for game in &mut result.manual {
                if game.id == entry.id {
                    *game = entry.clone();
                }
            }
        }
        self.games.sort_by(game_cmp);
        if was_selected {
            self.sync_selected_exe();
            self.default_scene_runtime();
            self.reload_proxies();
            if moved {settings_state::load_settings(self,&entry.id);}
        }
        self.ensure_selection();
    }

    pub fn push_toast(&mut self, tx: &mut Tx, tone: ToastTone, message: impl Into<String>) {
        tx.animated();
        if let Some(old)=self.toasts.last_mut().filter(|t|t.id==self.toast_seq) {
            old.hovered=false;
            old.expires=SystemTime::now()+Duration::from_millis(3500);
        }
        let expires = SystemTime::now() + Duration::from_secs(3);
        self.toast_seq = self.toast_seq.wrapping_add(1);
        self.toasts.push(Toast {
            hovered:false,
            id: self.toast_seq,
            tone,
            message: message.into(),
            expires,
        });
        if self.toasts.len() > 4 {
            let remove = self.toasts.len() - 4;
            self.toasts.drain(..remove);
        }
        self.toast_wake = self.toasts.iter().map(|t|t.expires).min();
        tx.wake_at_wall_time(self.toast_wake.unwrap_or(expires));
    }

    pub fn dismiss_toast(&mut self, id: u64) {
        self.toasts.retain(|toast| toast.id != id);
    }

    pub fn next_zoom(&mut self, delta: f32) {
        self.set_zoom(self.zoom+delta);
    }

    pub fn set_zoom(&mut self, zoom: f32) {
        self.zoom = (zoom.clamp(0.75, 1.75)*100.0).round()/100.0;
        self.prefs.zoom=self.zoom;
        if self.panel==Some(Panel::Preferences) {self.preview.zoom.replace_text(format!("{:.0}",self.zoom*100.0));}
        else {self.persist_preferences();}
    }

    pub fn persist_preferences(&mut self) {
        self.prefs.order=self.order;
        self.prefs.zoom=self.zoom;
        if !self.fixture_mode && !cfg!(test) {
            if let Some(handle)=self.handle.clone() {self.prefs.clone().save_async(handle);}
        }
    }

    pub fn start_launch(&mut self) {
        let Some(game) = self.selected_game().cloned() else { return };
        if self.fixture_mode || self.panel != Some(Panel::Launch) || self.launching {
            return;
        }
        let Some(path) = game.exe_path.filter(|p| super::management::warning(p).is_none()) else {return};
        let Some(handle) = self.handle.clone() else { return };
        self.launching = true;
        self.launch_error = None;
        let task = rune::task::spawn("launch game", move || {
            let result = app_core::launch_game(&game.id, &path);
            handle.update_if(move |s: &mut UiState, tx: &mut Tx| {
                s.launching = false;
                if s.panel == Some(Panel::Launch) && s.selected_id.as_ref() == Some(&game.id) {
                    s.launch_error = result.err();
                    if s.launch_error.is_none() { s.panel = None; }
                } else if let Err(error) = result {
                    s.push_toast(tx, ToastTone::Error, format!("Could not launch the game: {error}"));
                }
                true
            });
        });
        if let Err(error) = task {
            self.launching = false;
            self.launch_error = Some(error.to_string());
        }
    }

    pub fn start_open_folder(&mut self) {
        let Some(game) = self.selected_game().cloned() else { return };
        if self.fixture_mode || self.opening {
            return;
        }
        let Some(handle) = self.handle.clone() else { return };
        self.opening = true;
        let _ = rune::task::spawn("open game folder", move || {
            let result = app_core::open_path(game.install_dir.clone());
            handle.update_if(move |s: &mut UiState, tx: &mut Tx| {
                s.opening = false;
                if let Err(error) = result {
                    s.push_toast(tx, ToastTone::Error, format!("Could not open the folder: {error}"));
                }
                true
            });
        });
    }

    pub fn start_open_work_folder(&mut self) {
        if self.fixture_mode {return;}
        let Some(handle) = self.handle.clone() else { return };
        let Some(game) = self.selected_game().cloned() else { return };
        let _ = rune::task::spawn("open mod folder", move || {
            let result = app_core::open_path(game.work_dir.clone());
            handle.update_if(move |s: &mut UiState, tx: &mut Tx| {
                if let Err(error) = result {
                    s.push_toast(tx, ToastTone::Error, format!("Could not open the folder: {error}"));
                }
                true
            });
        });
    }

    pub fn apply_selected_exe(&mut self) {
        if self.fixture_mode {return;}
        let Some(game) = self.selected_game() else { return };
        if game.install.is_some() {
            self.selected_exe = game.exe_path.clone();
            return;
        }
        let Some(exe_path) = self.plan.target.clone().or_else(|| self.selected_exe.clone()) else { return };
        if self.settings.saving || self.applying_exe || game.exe_path.as_deref() == Some(exe_path.as_str()) {
            return;
        }
        let Some(handle) = self.handle.clone() else { return };
        let game_id = game.id.clone();
        self.applying_exe = true;
        let task = rune::task::spawn("set game executable", move || {
            let result = app_core::set_game_exe(game_id, exe_path);
            handle.update_if(move |s: &mut UiState, tx: &mut Tx| {
                s.applying_exe = false;
                match result {
                    Ok(entry) => {
                        if s.selected_id.as_ref() == Some(&entry.id) {s.panel = None;}
                        s.replace_game(entry);
                        s.default_scene_runtime();
                        s.push_toast(tx, ToastTone::Ok, "Game executable set");
                    }
                    Err(error) => {
                        s.push_toast(tx, ToastTone::Error, format!("Could not set that executable: {error}"));
                    }
                }
                true
            });
        });
        if let Err(error) = task {self.applying_exe = false; self.plan.error = Some(error.to_string());}
    }

    pub fn start_add_manual_game(&mut self, path: std::path::PathBuf,name:String,exe:String) {
        if self.adding || self.fixture_mode {
            return;
        }
        let Some(handle) = self.handle.clone() else { return };
        self.adding = true;
        let task = rune::task::spawn("add game folder", move || {
            let result = app_core::manual::add(path,name,exe);
            handle.update_if(move |s: &mut UiState, tx: &mut Tx| {
                s.adding = false;
                match result {
                    Ok(entry) => {
                        let name = entry.name.clone();
                        s.panel=None;
                        s.search.replace_text("");
                        s.filter=RailFilter::All;
                        s.compatibility=RailFilter::All;
                        s.clear_selection();
                        if let Some(scan)=&mut s.scan {scan.manual.push(entry.clone());}
                        s.replace_game(entry.clone());
                        if s.selected_id.as_ref()==Some(&entry.id) {
                            s.reload_proxies();
                            settings_state::load_settings(s,&entry.id);
                        } else {s.select_game(&entry.id);}
                        s.tab=WorkspaceTab::Overview;
                        tx.scroll_key_to(format!("game-row-{}",entry.id),12.0);
                        s.push_toast(tx, ToastTone::Ok, format!("{name} added"));
                    }
                    Err(error) => {
                        s.discovery.error=Some(error);
                    }
                }
                true
            });
        });
        if let Err(error)=task {self.adding=false;self.discovery.error=Some(error.to_string());}
    }

    pub fn ensure_cover(&mut self, game_id: &str) {
        if self.cover_cache.is_none() {
            return;
        }
        let Some(handle) = self.handle.clone() else { return };
        let Some(game) = self.games.iter().find(|game| game.id == game_id) else { return };
        if game.cover_urls.is_empty() {
            return;
        }
        let urls = game.cover_urls.clone();
        let local = game.app_id.and_then(|id| super::artwork::folder(self,id));
        let id = game.id.clone();

        let finished = self
            .covers
            .get(&id)
            .is_some_and(|slot| slot.image.is_some() || slot.loading || slot.failed);
        if finished {
            if self.cover_lru.iter().any(|entry| entry == &id) {
                self.cover_lru.retain(|entry| entry != &id);
            }
            self.cover_lru.push_back(id);
            return;
        }
        match self.covers.get_mut(&id) {
            Some(slot) => slot.loading = true,
            None => {
                self.covers.insert(
                    id.clone(),
                    CoverSlot {
                        image: None,
                        loading: true,
                        failed: false,
                    },
                );
            }
        }
        self.cover_lru.push_back(id.clone());
        while self.cover_lru.len() > 36 {
            if let Some(old) = self.cover_lru.pop_front() {
                if old != self.selected_id.clone().unwrap_or_default() {
                    self.covers.remove(&old);
                } else {
                    self.cover_lru.push_back(old);
                    break;
                }
            }
        }

        let _ = rune::task::spawn("load game cover", move || {
            let mut result = local.as_deref().and_then(super::artwork::icon);
            for url in urls {
                if result.is_some() { break; }
                let fetched: Result<Vec<u8>, String> = (|| {
                    let client = reqwest::blocking::Client::builder()
                        .user_agent("MFG-Unlocker-GUI")
                        .timeout(Duration::from_secs(20))
                        .build()
                        .map_err(|error| error.to_string())?;
                    let response = client
                        .get(&url)
                        .send()
                        .and_then(reqwest::blocking::Response::error_for_status)
                        .map_err(|error| error.to_string())?;
                    if response.content_length().is_some_and(|size| size > 4 * 1024 * 1024) {
                        return Err("cover is too large".to_string());
                    }
                    Ok(response.bytes().map_err(|error| error.to_string())?.to_vec())
                })();
                if let Ok(bytes) = fetched {
                    result = Some(bytes);
                    break;
                }
            }
            handle.update_if(move |s: &mut UiState, tx: &mut Tx| {
                let Some(slot) = s.covers.get_mut(&id) else { return false };
                slot.loading = false;
                match result {
                    Some(bytes) => {
                        if let Some(cache) = &s.cover_cache {
                            tx.animated();
                            slot.image = Some(cache.load_scaled(bytes, 40.0, 2.0));
                        }
                    }
                    None => slot.failed = true,
                }
                true
            });
        });
    }

    pub fn proxy_available(&self) -> bool {
        !self.proxy_loading && self.proxy_error.is_none() && self.proxy_options.iter().any(|option| option.name == self.dll_name)
    }

    pub fn needs_replace(&self) -> bool {
        let Some(game) = self.selected_game() else { return false };
        let Some(install) = &game.install else { return false };
        let target_version = self.release.as_ref().map(|release| release.tag.as_str());
        install.dll_name != self.dll_name
            || install.version.as_deref() != target_version
            || self.install_streamline != install.streamline || self.plan.target.is_some()
    }

    pub fn reload_proxies(&mut self) {
        if self.fixture_mode {
            return;
        }
        let Some(handle) = self.handle.clone() else { return };
        let Some(game) = self.selected_game().cloned() else {
            self.proxy_options.clear();
            self.proxy_error = None;
            self.proxy_loading = false;
            return;
        };
        self.proxy_ticket = self.proxy_ticket.wrapping_add(1);
        let ticket = self.proxy_ticket;
        self.proxy_loading = true;
        self.proxy_error = None;
        let target = self.plan.target.clone();
        let task = rune::task::spawn("read proxy names", move || {
            let result = match &target {
                Some(path) => app_core::deployment::inspect(&game,path).map(|(options,report)|(options,Some(report))),
                None => app_core::proxy_names(game.id.clone()).map(|options|(options,None)),
            };
            handle.update_if(move |s: &mut UiState, _tx: &mut Tx| {
                if s.proxy_ticket != ticket || s.plan.target != target || s.selected_id.as_ref() != Some(&game.id) {
                    return false;
                }
                s.proxy_loading = false;
                match result {
                    Ok((options,probe)) => {
                        s.plan.probe = probe;
                        if target.is_some() {s.default_scene_runtime();}
                        let keep_current = options.iter().any(|option| option.name == s.dll_name);
                        if !keep_current {
                            s.dll_name = options.first().map(|option| option.name.clone()).unwrap_or_default();
                        }
                        s.proxy_options = options;
                        s.proxy_error = None;
                    }
                    Err(error) => {
                        s.proxy_options.clear();
                        s.dll_name.clear();
                        s.proxy_error = Some(error);
                    }
                }
                true
            });
        });
        if let Err(e) = task {self.proxy_loading = false; self.proxy_error = Some(e.to_string());}
    }

    pub fn request_install(&mut self) {
        if !self.proxy_available() || self.install_busy.is_some() {
            return;
        }
        self.install_error = None;
        self.install_dialog = InstallDialogMode::Replace;
    }

    pub fn request_undo(&mut self) {
        if self.selected_game().is_some_and(|game| game.install.is_some()) && self.install_busy.is_none() {
            self.install_error = None;
            self.install_dialog = InstallDialogMode::Undo;
        }
    }

    pub fn cancel_install_dialog(&mut self) {
        if self.install_busy.is_none() {
            self.install_error = None;
            self.install_dialog = InstallDialogMode::None;
        }
    }

    pub fn start_install(&mut self) {
        if self.fixture_mode || !self.proxy_available() || self.install_busy.is_some() || self.install_dialog != InstallDialogMode::Replace {
            return;
        }
        let Some(handle) = self.handle.clone() else { return };
        let Some(game) = self.selected_game().cloned() else { return };
        let Some(exe) = self.plan.selected(&game).map(str::to_owned) else {return};
        let Some(release) = self.release.clone() else {return};
        let dll = self.dll_name.clone();
        let streamline = self.install_streamline;
        self.install_busy = Some(0);
        self.install_error = None;
        let task = rune::task::spawn("install mod", move || {
            let result = app_core::deployment::apply(&game,&exe,&dll,streamline,&release, |step| {
                handle.update_if(move |s: &mut UiState, _: &mut Tx| {
                    if s.install_busy.is_none() {return false;}
                    s.install_busy = Some(step);
                    true
                });
            });
            handle.update_if(move |s: &mut UiState, tx: &mut Tx| {
                s.install_busy = None;
                match result {
                    Ok(updated) => {
                        s.install_dialog = InstallDialogMode::None;
                        if s.selected_id.as_ref()==Some(&game.id) {s.dll_name.clone_from(&dll);}
                        s.replace_game(updated);
                        if s.prefs.pinned.remove(&game.id) {s.persist_preferences();}
                        if s.selected_id.as_ref()==Some(&game.id) {s.panel=None;}
                        if game.install.is_none() && s.selected_id.as_ref()==Some(&game.id) {
                            s.install_dialog = InstallDialogMode::Installed;
                        } else {
                            s.push_toast(tx, ToastTone::Ok, format!("{dll} installed for {}", game.name));
                        }
                    }
                    Err(error) => {
                        if s.selected_id.as_ref()==Some(&game.id) {s.install_error = Some(error);}
                        else {s.install_dialog=InstallDialogMode::None; s.push_toast(tx, ToastTone::Error, format!("Install failed: {error}"));}
                    }
                }
                true
            });
        });
        if let Err(e) = task {self.install_busy = None; self.install_error = Some(e.to_string());}
    }

    pub fn start_undo(&mut self) {
        if self.fixture_mode || self.install_busy.is_some() || !matches!(self.install_dialog, InstallDialogMode::Restore | InstallDialogMode::Undo) {
            return;
        }
        let restore = self.install_dialog == InstallDialogMode::Restore;
        let Some(handle) = self.handle.clone() else { return };
        let Some(game) = self.selected_game().cloned() else { return };
        self.install_busy = Some(0);
        self.install_error = None;
        let task = rune::task::spawn("undo mod install", move || {
            let removed = app_core::remove_reviewed(&game, restore);
            let refreshed = if removed.is_ok() {
                handle.update_if(|s: &mut UiState,_: &mut Tx| {s.install_busy=Some(1);true});
                Some(app_core::rescan_game(game.id.clone()))
            } else {
                None
            };
            handle.update_if(move |s: &mut UiState, tx: &mut Tx| {
                s.install_busy = None;
                match removed {
                    Err(error) => {
                        if s.selected_id.as_ref()==Some(&game.id) {s.install_error = Some(error);}
                        else {s.install_dialog=InstallDialogMode::None; s.push_toast(tx, ToastTone::Error, error);}
                    }
                    Ok(()) => {
                        s.install_dialog = InstallDialogMode::None;
                        if restore {s.prefs.pinned.insert(game.id.clone());} else {s.prefs.pinned.remove(&game.id);}
                        s.persist_preferences();
                        if s.selected_id.as_ref()==Some(&game.id) {s.panel=None;}
                        match refreshed {
                            Some(Ok(entry)) => {
                                let restored = entry.install.clone();
                                s.replace_game(entry);
                                s.default_scene_runtime();
                                if let Some(build) = restored {
                                    s.push_toast(
                                        tx,
                                        ToastTone::Ok,
                                        format!("Older build restored: {}", build.version.unwrap_or_else(|| "unknown version".into())),
                                    );
                                } else {
                                    s.push_toast(tx, ToastTone::Ok, format!("Mod uninstalled for {}", game.name));
                                }
                            }
                            Some(Err(error)) => {
                                if let Some(mut current) = s.games.iter().find(|entry| entry.id == game.id).cloned() {
                                    if restore {
                                        if let Some(i) = &mut current.install {
                                            if let Some(old) = i.previous.take() {
                                                i.version = old.version;
                                                i.sha256 = old.sha256;
                                                i.streamline = false;
                                            }
                                        }
                                    } else {current.install = None;}
                                    s.replace_game(current);
                                    s.default_scene_runtime();
                                }
                                let message = format!("The installation changed, but the folder could not be read again: {error}");
                                s.install_error = Some(message.clone());
                                s.push_toast(tx, ToastTone::Warn, message);
                            }
                            None => {}
                        }
                        s.reload_proxies();
                    }
                }
                true
            });
        });
        if let Err(e) = task {self.install_busy = None; self.install_error = Some(e.to_string());}
    }
}

pub fn poll(state: &mut UiState, now: f64, tx: &mut Tx) -> bool {
    super::sessions::poll(state,tx);
    super::artwork::request(state);
    let before = state.toasts.len();
    if !state.toasts.is_empty() {
        let now = SystemTime::now();
        state.toasts.retain(|toast| toast.hovered || toast.expires > now);
        if state.toasts.len()!=before {tx.animated();}
        if let Some(next) = state.toasts.iter().filter(|toast|!toast.hovered).map(|toast| toast.expires).min() {
            if state.toast_wake != Some(next) {
                state.toast_wake = Some(next);
                tx.wake_at_wall_time(next);
            }
        } else {
            state.toast_wake = None;
        }
    }
    let diag_changed = diagnostics_state::poll(state, tx);
    let edited = state.tab == WorkspaceTab::Settings && state.settings.sync_form_from_buffers();
    let refilter=state.search.text!=state.last_search && !state.settings.saving && state.panel.is_none() && state.pending_intent.is_none();
    if refilter {super::library::refresh(state,tx);}
    let preview=prefs::preview(state);
    let animating=super::motion::animate(state,now,tx);
    super::motion::expire(state) || animating || state.toasts.len() != before || diag_changed || edited || refilter || preview
}

fn group_rank(game: &GameEntry) -> u8 {
    if game.install.is_some() {
        0
    } else if compatible(&game.compat.state) {
        1
    } else {
        2
    }
}

fn compatible(state: &str) -> bool {
    matches!(state, "supported" | "likely" | "scene-feed" | "scene-candidate")
}

pub fn game_cmp(a: &GameEntry, b: &GameEntry) -> Ordering {
    group_rank(a)
        .cmp(&group_rank(b))
        .then_with(|| natural_cmp(&a.name, &b.name))
}

fn natural_cmp(a: &str, b: &str) -> Ordering {
    let mut ai = a.chars().peekable();
    let mut bi = b.chars().peekable();
    loop {
        match (ai.next(), bi.next()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(ac), Some(bc)) => {
                if ac.is_ascii_digit() && bc.is_ascii_digit() {
                    let mut an = ac.to_string();
                    let mut bn = bc.to_string();
                    while ai.peek().is_some_and(|c| c.is_ascii_digit()) {
                        an.push(ai.next().unwrap());
                    }
                    while bi.peek().is_some_and(|c| c.is_ascii_digit()) {
                        bn.push(bi.next().unwrap());
                    }
                    let an = an.trim_start_matches('0');
                    let bn = bn.trim_start_matches('0');
                    let ord = an.len().cmp(&bn.len()).then_with(|| an.cmp(bn));
                    if ord != Ordering::Equal {
                        return ord;
                    }
                } else {
                    let ord = ac.to_lowercase().next().cmp(&bc.to_lowercase().next());
                    if ord != Ordering::Equal {
                        return ord;
                    }
                }
            }
        }
    }
}

pub fn start_scan(state: &mut UiState, force: bool) {
    if state.fixture_mode {return;}
    let Some(handle) = state.handle.clone() else { return };
    let preview=state.scan.is_none();
    state.scanning = true;
    state.scan_ticket = state.scan_ticket.wrapping_add(1);
    let ticket = state.scan_ticket;
    state.scan_progress = Some(ScanProgress::stage("Checking the saved library"));
    if state.scan.is_none() {
        state.phase = LoadPhase::Loading;
    }
    let first_run = !state.auto_update_started;
    let progress_handle = handle.clone();
    let progress = move |update: ScanProgress| {
        let _ = progress_handle.update_if(move |s: &mut UiState, _tx: &mut Tx| {
            if s.scan_ticket != ticket || !s.scanning {
                return false;
            }
            s.scan_progress = Some(update);
            true
        });
    };
    let task = rune::task::spawn("scan games", move || {
        if preview {
            if let Some(cached)=app_core::cached_scan() {
                handle.update_if(move |s:&mut UiState,_:&mut Tx| {
                    if s.scan_ticket!=ticket || !s.scanning || s.scan.is_some() {return false;}
                    s.apply_scan(cached);
                    true
                });
            }
        }
        let result = app_core::scan_all_reporting(force, progress);
        handle.update_if(move |s: &mut UiState, tx: &mut Tx| {
            if s.scan_ticket != ticket {
                return false;
            }
            s.scanning = false;
            s.scan_progress = None;
            let was_refresh = s.refreshing;
            s.refreshing = false;
            let had_library = s.scan.is_some();
            match result {
                Ok(scan) => {
                    if had_library {
                        s.apply_refresh(scan);
                    } else {
                        s.apply_scan(scan);
                    }
                    if was_refresh {super::sources::refreshed(s,tx);}
                    tx.instant();
                }
                Err(error) => {
                    super::sources::failed(s,error,tx);
                    return true;
                }
            }
            if (first_run && !s.auto_update_started) || was_refresh {
                s.auto_update_started = true;
                start_auto_update(s,true,s.prefs.automatic);
                start_app_update_check(s);
            }
            true
        });
    });
    if let Err(error)=task {
        state.scanning=false;
        state.refreshing=false;
        state.scan_progress=None;
        if state.scan.is_none() {state.phase=LoadPhase::Error(error.to_string());}
        state.sources.error=Some(error.to_string());
        state.panel=Some(Panel::ScanResults);
    }
}

pub fn start_auto_update(state: &mut UiState, refresh: bool,install:bool) {
    if state.auto_update_busy || state.fixture_mode {
        return;
    }
    let Some(handle) = state.handle.clone() else { return };
    state.auto_update_busy = true;
    state.update_progress=Some(ScanProgress::stage("Checking mod releases"));
    state.auto_update_ticket = state.auto_update_ticket.wrapping_add(1);
    let ticket = state.auto_update_ticket;
    let retry=refresh && !install && state.updates.package_error.is_some();
    let reviewed=if !refresh {state.release.clone()} else {None};
    let targets=if install {super::updates::targets(state,!refresh)} else {Vec::new()};
    state.updating_all=false;
    let task = rune::task::spawn("check mod release", move || {
        let report = app_core::auto_update(refresh,&targets,reviewed.as_ref(),retry,|progress| {
            handle.update_if(move |s:&mut UiState,_:&mut Tx| {
                if s.auto_update_ticket!=ticket || !s.auto_update_busy || s.update_progress.as_ref()==Some(&progress) {return false;}
                s.updating_all=progress.total>0;
                s.update_progress=Some(progress);
                true
            });
        });
        handle.update_if(move |s: &mut UiState, tx: &mut Tx| {
            if s.auto_update_ticket != ticket {
                return false;
            }
            s.auto_update_busy = false;
            s.update_progress=None;
            match report {
                Ok(report) => apply_auto_update(s, report, tx),
                Err(error) => {
                    s.updating_all = false;
                    s.release_failed = true;
                    s.updates.error=Some(error.clone());
                    s.push_toast(tx, ToastTone::Error, error);
                }
            }
            true
        });
    });
    if let Err(error)=task {
        state.auto_update_busy=false;state.updating_all=false;state.update_progress=None;
        state.updates.error=Some(error.to_string());
    }
}

fn apply_auto_update(state: &mut UiState, report: AutoUpdateReport, tx: &mut Tx) {
    state.updating_all = false;
    state.updates.error=report.offline.clone();
    state.updates.package_error=report.package_error.clone();
    state.updates.failures=report.failed.clone();
    if let Some(error)=&report.package_error {state.push_toast(tx,ToastTone::Error,error.clone());}
    match &report.release {
        Some(release) => {
            state.release = Some(release.clone());
            state.release_failed = report.offline.is_some() || report.package_error.is_some();
        }
        None => state.release_failed = true,
    }

    if report.updated.len() == 1 {
        state.push_toast(
            tx,
            ToastTone::Ok,
            format!("Mod updated to {}", report.updated[0].to),
        );
    } else if report.updated.len() > 1 {
        state.push_toast(
            tx,
            ToastTone::Ok,
            format!("{} games updated to {}", report.updated.len(), report.updated[0].to),
        );
    } else if report.downloaded {
        let message = match &report.release {
            Some(release) => format!("Downloaded MFG Unlocker {}", release.tag),
            None => "Downloaded the newest MFG Unlocker build".to_string(),
        };
        state.push_toast(tx, ToastTone::Info, message);
    }
    if let Some(first) = report.failed.first() {
        let message = if report.failed.len() > 2 {
            format!("{first} (+{} more)", report.failed.len() - 1)
        } else {
            first.clone()
        };
        state.push_toast(tx, ToastTone::Warn, message);
    }
    // An update only replaces the tracked proxy. Keep the selected program and any open draft.
    if !report.updated.is_empty() {
        let updates:HashMap<_,_>=report.updated.iter().map(|u|(u.game_id.as_str(),u)).collect();
        let sync=|game:&mut GameEntry| {
            if let Some(update)=updates.get(game.id.as_str()) {
                if game.install.as_ref().is_some_and(|i|i.version==update.from && i.dll_name==update.install.dll_name) {
                    game.install=Some(update.install.clone());
                }
            }
        };
        state.games.iter_mut().for_each(sync);
        if let Some(scan)=&mut state.scan {scan.scan.games.iter_mut().chain(&mut scan.manual).for_each(sync);}
    }
}

pub fn start_app_update_check(state: &mut UiState) {
    if state.app_check_busy || state.fixture_mode {
        return;
    }
    let Some(handle) = state.handle.clone() else { return };
    state.app_check_busy = true;
    state.app_check_ticket = state.app_check_ticket.wrapping_add(1);
    let ticket = state.app_check_ticket;
    let task = rune::task::spawn("check app release", move || {
        let result = app_core::app_update_check();
        handle.update_if(move |s: &mut UiState, _tx: &mut Tx| {
            if s.app_check_ticket != ticket {
                return false;
            }
            s.app_check_busy = false;
            match result {
                Ok(update)=>{
                    s.updates.app_error=None;
                    s.updates.app=Some(update.clone());
                    if update.available && s.picker.is_none() && s.panel.is_none() && s.bulk.is_none() && s.pending_intent.is_none() && s.tab==WorkspaceTab::Overview && s.install_dialog==InstallDialogMode::None {
                        s.app_update=Some(update);
                    }
                }
                Err(error)=>s.updates.app_error=Some(error),
            }
            true
        });
    });
    if let Err(error)=task {state.app_check_busy=false;state.updates.app_error=Some(error.to_string());}
}

pub fn dismiss_app_update(state: &mut UiState) {
    if !state.app_update_installing {
        state.app_update = None;
        state.app_update_error = None;
    }
}

pub fn install_app_update(state: &mut UiState) {
    if state.app_update_installing || state.fixture_mode || super::updates::restart_block(state).is_some() {
        return;
    }
    let Some(reviewed)=state.app_update.clone() else {return};
    let Some(handle) = state.handle.clone() else { return };
    state.app_update_installing = true;
    state.app_update_error = None;
    let task = rune::task::spawn("install app update", move || {
        let result = app_core::app_update_install(&reviewed);
        handle.update_if(move |s: &mut UiState, tx: &mut Tx| {
            match result {
                Ok(()) => {
                    s.app_update_installing = false;
                    tx.quit();
                }
                Err(error) => {
                    s.app_update_installing = false;
                    s.app_update_error = Some(error);
                }
            }
            true
        });
    });
    if let Err(error)=task {state.app_update_installing=false;state.app_update_error=Some(error.to_string());}
}

pub fn start_refresh(state: &mut UiState) {
    if state.refreshing || state.scanning || state.fixture_mode || state.sources.merging {
        return;
    }
    state.panel=Some(Panel::Refreshing);
    state.sources.error=None;
    state.refreshing = true;
    start_scan(state, true);
}

pub fn request_refresh(state: &mut UiState) {
    if state.settings.saving {return;}
    state.settings.sync_form_from_buffers();
    if state.settings.dirty() {
        state.pending_intent = Some(PendingIntent::Rescan);
    } else {
        start_refresh(state);
    }
}
