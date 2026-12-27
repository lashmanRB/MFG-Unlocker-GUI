use std::collections::HashMap;
use std::path::PathBuf;
use rune::Tx;
use crate::{app_core, settings};
use crate::model::{GameEntry, GameSettings};
use super::fields;
use super::settings_state::{Editor, SettingsUi};
use super::state::{PendingIntent, ToastTone, UiState, WorkspaceTab};

type Scope = (String, PathBuf);
struct Draft {
    base: GameSettings,
    form: GameSettings,
    editor: Editor,
    folder: String,
}

#[derive(Default)]
pub(super) struct Profiles {
    pub folder: String,
    work: PathBuf,
    data: PathBuf,
    parked: HashMap<Scope, Draft>,
    fixtures: HashMap<Scope, GameSettings>,
    pending: Option<GameSettings>,
    undo: Option<(u64, GameSettings)>,
}

impl Profiles {
    pub(super) fn has_parked(&self) -> bool {!self.parked.is_empty()}
    pub(super) fn preset_target(&self) -> app_core::PresetTarget {
        app_core::PresetTarget{work:self.work.clone(),data:self.data.clone()}
    }
}

pub(super) fn marked(ui:&SettingsUi,game:&GameEntry) -> bool {
    (ui.game_id.as_ref()==Some(&game.id) && ui.drafts.folder==game.work_dir && ui.dirty()) ||
        ui.drafts.parked.iter().any(|((id,_),draft)|id==&game.id && draft.folder==game.work_dir)
}

pub(super) fn park(ui:&mut SettingsUi,fixture:bool) {
    ui.sync_form_from_buffers();
    ui.drafts.undo=None;
    ui.drafts.pending=None;
    let editor=std::mem::take(&mut ui.editor);
    let (Some(id),Some(base),Some(form))=(ui.game_id.clone(),ui.saved.take(),ui.form.take()) else {return};
    let key=(id,ui.drafts.work.clone());
    if fixture {ui.drafts.fixtures.insert(key.clone(),base.clone());}
    if base!=form || !editor.invalid.is_empty() || editor.guide.is_some() {
        ui.drafts.parked.insert(key,Draft{base,form,editor,folder:ui.drafts.folder.clone()});
    }
}

pub(super) fn restore_fixture(ui:&mut SettingsUi,id:&str,work:PathBuf) {
    let form=ui.drafts.fixtures.remove(&(id.to_owned(),work.clone())).unwrap_or_default();
    restore(ui,id,work.clone(),work,form);
}

pub(super) fn restore(ui:&mut SettingsUi,id:&str,work:PathBuf,data:PathBuf,saved:GameSettings) {
    let draft=ui.drafts.parked.remove(&(id.to_owned(),work.clone()));
    ui.drafts.work=work;
    ui.drafts.data=data;
    ui.seed(id,saved.clone());
    if let Some(draft)=draft {
        ui.editor=draft.editor;
        if saved==draft.base {
            ui.form=Some(draft.form);
        } else {
            let mut merged=saved;
            if draft.form.dlss5_extra!=draft.base.dlss5_extra {merged.dlss5_extra=draft.form.dlss5_extra.clone();}
            for field in fields::all() {
                let value=field.raw(&draft.form);
                if value!=field.raw(&draft.base) {field.assign(&mut merged,&value);}
            }
            ui.form=Some(merged);
            ui.sync_valid_buffers();
            ui.warnings.push("Settings changed on disk. Review your edits against the current profile before applying.".into());
            ui.editor.guide=None;
            ui.editor.review=true;
            ui.editor.search.replace_text("");
        }
    }
}

pub(super) fn back(s:&mut UiState,tx:&mut Tx) {
    if s.settings.saving {return;}
    if s.settings.editor.guide.is_some() {super::wizard_state::close(s);return;}
    s.settings.sync_form_from_buffers();
    if s.settings.dirty() {s.pending_intent=Some(PendingIntent::Back);}
    else {overview(s,tx);}
}

pub(super) fn overview(s:&mut UiState,tx:&mut Tx) {
    s.settings.editor.review=false;
    s.settings.editor.search.replace_text("");
    s.tab=WorkspaceTab::Overview;
    tx.focus("tab-Settings",false);
}

#[derive(Clone,Copy,PartialEq,Eq)]
enum Save { Apply, Quick, Replace, Undo }

pub(super) fn apply(s:&mut UiState,tx:&mut Tx) {
    s.settings.sync_form_from_buffers();
    if !s.settings.dirty() || !s.settings.editor.invalid.is_empty() {return;}
    if let Some(next)=s.settings.form.clone() {submit(s,tx,next,Save::Apply);}
}

pub(super) fn quick(s:&mut UiState,tx:&mut Tx,edit:impl FnOnce(&mut GameSettings)) {
    let ui=&mut s.settings;
    if ui.saving || ui.loading {return;}
    ui.sync_form_from_buffers();
    let (Some(saved),Some(form))=(&ui.saved,&ui.form) else {return};
    let mut next=saved.clone();
    edit(&mut next);
    if next==*saved {return;}
    let target=next.dynamic_target_frame_rate!=saved.dynamic_target_frame_rate;
    let enabled=(next.mode=="fixed" && next.multiplier==1)!=(saved.mode=="fixed" && saved.multiplier==1);
    let conflict=fields::all().iter().any(|f| {
        let touches=(target && matches!(f.key,"custom-fps"|"lock-refresh")) ||
            (enabled && matches!(f.key,"mode"|"multiplier")) || f.raw(saved)!=f.raw(&next);
        touches && (ui.editor.invalid.contains(f.key) || f.raw(saved)!=f.raw(form))
    });
    if conflict || ui.editor.guide.is_some() {
        ui.drafts.pending=Some(next);
        s.pending_intent=Some(PendingIntent::Quick);
    } else {submit(s,tx,next,Save::Quick);}
}

pub(super) fn replace(s:&mut UiState,tx:&mut Tx) {
    if let Some(next)=s.settings.drafts.pending.take() {submit(s,tx,next,Save::Replace);}
}

pub(super) fn can_undo(s:&UiState,id:u64) -> bool {
    !s.settings.saving && s.tab==WorkspaceTab::Overview && s.panel.is_none() && s.pending_intent.is_none()
        && s.settings.editor.guide.is_none() && s.bulk.is_none() && s.app_update.is_none() && s.install_dialog==super::state::InstallDialogMode::None
        && s.toasts.iter().any(|toast|toast.id==id)
        && s.settings.drafts.undo.as_ref().is_some_and(|(key,_)|*key==id)
}

pub(super) fn undo(s:&mut UiState,tx:&mut Tx,id:u64) {
    if !can_undo(s,id) {return;}
    if let Some((_,previous))=s.settings.drafts.undo.clone() {submit(s,tx,previous,Save::Undo);}
}

fn submit(s:&mut UiState,tx:&mut Tx,next:GameSettings,kind:Save) {
    let Some(game)=s.selected_game() else {return};
    let ui=&s.settings;
    if ui.saving || s.applying_exe || ui.game_id.as_ref()!=Some(&game.id) || ui.drafts.folder!=game.work_dir {return;}
    let Some(previous)=ui.saved.clone() else {return};
    if s.fixture_mode {finish(s,tx,kind,previous,next,Vec::new());return;}
    let Some(handle)=s.handle.clone() else {return};
    let id=game.id.clone();
    let ticket=ui.ticket;
    let work=ui.drafts.work.clone();
    let data=ui.drafts.data.clone();
    s.settings.saving=true;
    let task=rune::task::spawn("save game settings",move || {
        let result=app_core::with_state_lock(|| {
            if app_core::game_work_dir(&id)?!=work || app_core::mod_data_dir(&work)!=data {
                return Err("The game folder changed. Reload settings before applying.".to_owned());
            }
            if settings::read(&data)?!=previous {
                return Err("Settings changed on disk. Reload to review your edits before applying.".to_owned());
            }
            let report=settings::write(&data,&next)?;
            let observed=settings::read(&data)?;
            Ok((report,observed))
        });
        handle.update_if(move |s:&mut UiState,tx:&mut Tx| {
            if s.settings.ticket!=ticket || s.settings.game_id.as_ref()!=Some(&id) {return false;}
            tx.animated();
            s.settings.saving=false;
            match result {
                Ok((report,observed)) if report.ok=>finish(s,tx,kind,previous,observed,report.warnings),
                Ok((report,observed))=>{
                    s.settings.saved=Some(observed);
                    s.settings.drafts.undo=None;
                    failed(s,tx,report.warnings.join("\n"));
                }
                Err(error)=>failed(s,tx,error),
            }
            true
        });
    });
    if let Err(error)=task {
        s.settings.saving=false;
        failed(s,tx,error.to_string());
    }
}

fn failed(s:&mut UiState,tx:&mut Tx,error:String) {
    s.settings.save_error=Some(error.clone());
    s.push_toast(tx,ToastTone::Error,error);
}

fn finish(s:&mut UiState,tx:&mut Tx,kind:Save,previous:GameSettings,saved:GameSettings,warnings:Vec<String>) {
    if matches!(kind,Save::Quick|Save::Replace) && previous.mode=="fixed" && saved.mode=="fixed"
        && previous.multiplier>1 && saved.multiplier>1 && previous.multiplier!=saved.multiplier {
        super::motion::flash(s,tx,saved.multiplier);
    } else {s.marks=None;}
    let ui=&mut s.settings;
    if matches!(kind,Save::Quick|Save::Undo) && ui.dirty() {
        if let Some(form)=&mut ui.form {
            for field in fields::all() {
                if field.raw(form)==field.raw(&previous) && field.raw(&previous)!=field.raw(&saved) {
                    field.assign(form,&field.raw(&saved));
                }
            }
            form.has_ini_file=saved.has_ini_file;
            if form.dlss5_extra==previous.dlss5_extra {form.dlss5_extra=saved.dlss5_extra.clone();}
            form.has_control_file=saved.has_control_file;
        }
        ui.sync_valid_buffers();
    } else {
        ui.form=Some(saved.clone());
        ui.sync_buffers();
    }
    ui.saved=Some(saved);
    if matches!(kind,Save::Apply|Save::Replace) {ui.editor.guide=None;}
    ui.save_error=None;
    ui.warnings=warnings;
    if let Some((id,_))=ui.drafts.undo.take() {s.dismiss_toast(id);}
    if !s.settings.warnings.is_empty() {
        s.push_toast(tx,ToastTone::Warn,"Saved, with warnings to check in game settings");
    } else if kind==Save::Undo {
        s.push_toast(tx,ToastTone::Ok,"Previous settings restored");
    } else {
        if kind==Save::Apply {overview(s,tx);}
        let message=s.selected_game().map_or_else(||"Settings applied".into(),|game|format!("Settings applied to {}",game.name));
        s.push_toast(tx,ToastTone::Ok,message);
    }
    if kind!=Save::Undo {
        s.settings.drafts.undo=Some((s.toast_seq,previous));
        if let Some(toast)=s.toasts.last_mut() {
            toast.expires=std::time::SystemTime::now()+std::time::Duration::from_millis(5500);
            tx.wake_at_wall_time(toast.expires);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draft_reload_retains_invalid_input_and_picks_up_external_changes() {
        let mut ui=SettingsUi::default();
        let work=PathBuf::from("game/bin");
        let data=work.join("MFG-Unlocker");
        restore(&mut ui,"game",work.clone(),data.clone(),GameSettings::default());
        ui.form.as_mut().unwrap().dlss_quality=7;
        ui.editor.inputs.get_mut("dlss-low").unwrap().replace_text("12");
        park(&mut ui,false);
        let changed=GameSettings{vsync_mode:2,dlss_dynamic_high:91,..GameSettings::default()};
        restore(&mut ui,"game",work,data,changed.clone());
        assert_eq!(ui.saved,Some(changed));
        let draft=ui.form.as_ref().unwrap();
        assert_eq!((draft.vsync_mode,draft.dlss_quality,draft.dlss_dynamic_high),(2,7,91));
        assert_eq!(ui.editor.inputs["dlss-high"].text,"91");
        assert_eq!(ui.editor.inputs["dlss-low"].text,"12");
        assert!(ui.editor.invalid.contains("dlss-low"));
        assert!(ui.editor.review);
    }
}
