use rune::{Key, KeyEvent, PointerButton, TextEdit, Tx};

use crate::app_core;
use crate::dlss5::PresetInfo;
use crate::model::GameSettings;

use super::keys;
use super::fields::{self,Control,Field,Section};
use std::collections::{HashMap,HashSet};
use super::state::{ToastTone, UiState};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CaptureTarget {
    ToggleKey,
    Keybind(String),
}

#[derive(Default)]
pub(super) struct Editor {
    pub guide: Option<super::wizard_state::WizardUi>,
    pub section: Section,
    pub search: TextEdit,
    pub review: bool,
    pub presets: bool,
    pub help: Option<&'static str>,
    pub custom_mip: bool,
    pub inputs: HashMap<&'static str,TextEdit>,
    pub invalid: HashSet<&'static str>,
    typed: HashMap<&'static str,String>,
}

impl Editor {
    pub fn select(&mut self,section:Section) {
        self.section=section;
        self.search.replace_text("");
        self.help=None;
        self.review=false;
        self.presets=false;
    }

    fn fill(&mut self,key:&'static str,value:String) {
        self.invalid.remove(key);
        self.inputs.entry(key).or_default().replace_text(value.clone());
        self.typed.insert(key,value);
    }

    fn update(&mut self,form:&GameSettings,field:Field) {
        if matches!(field.control,Control::Text|Control::Number{..}) {
            self.fill(field.key,field.raw(form));
        } else if field.key=="scene-mip" {
            let raw=&form.scene_feed_mip_bias;
            self.custom_mip=raw.parse::<f32>().is_ok() && !matches!(raw.as_str(),"-0.50"|"-1.00"|"-1.50"|"-2.00"|"-3.00");
            self.fill(field.key,if self.custom_mip {raw.clone()} else {"-1.00".into()});
        }
    }
}

pub struct SettingsUi {
    pub(super) drafts: super::drafts::Profiles,
    pub editor: Editor,
    pub import: super::profile_files::Import,
    pub game_id: Option<String>,
    pub form: Option<GameSettings>,
    pub saved: Option<GameSettings>,
    pub loading: bool,
    pub error: Option<String>,
    pub saving: bool,
    pub save_error: Option<String>,
    pub warnings: Vec<String>,
    pub ticket: u64,
    pub preset_name: TextEdit,
    pub mod_source: super::looks::Source,
    pub preset_import: TextEdit,
    pub presets: Vec<PresetInfo>,
    pub presets_game: Option<String>,
    pub presets_loading: bool,
    pub presets_error: Option<String>,
    pub presets_busy: Option<String>,
    pub presets_ticket: u64,
    pub capture: Option<CaptureTarget>,
    pub capture_note: String,
}

impl Default for SettingsUi {
    fn default() -> Self {
        Self {
            drafts: super::drafts::Profiles::default(),
            editor: Editor::default(),
            import: super::profile_files::Import::default(),
            game_id: None,
            form: None,
            saved: None,
            loading: false,
            error: None,
            saving: false,
            save_error: None,
            warnings: Vec::new(),
            ticket: 0,
            preset_name: TextEdit::default(),
            mod_source: Default::default(),
            preset_import: TextEdit::default(),
            presets: Vec::new(),
            presets_game: None,
            presets_loading: false,
            presets_error: None,
            presets_busy: None,
            presets_ticket: 0,
            capture: None,
            capture_note: "Click, then press one key. Empty keeps the mod's default (Backspace).".into(),
        }
    }
}

impl SettingsUi {
    pub fn dirty(&self) -> bool {
        match (&self.form, &self.saved) {
            (Some(form), Some(saved)) => form != saved || !self.editor.invalid.is_empty(),
            _ => false,
        }
    }

    pub fn sync_buffers(&mut self) {
        let Some(form) = &self.form else { return };
        for &field in fields::all() { self.editor.update(form,field); }
    }

    pub(super) fn sync_valid_buffers(&mut self) {
        let Some(form)=&self.form else {return};
        for &field in fields::all() {
            if !self.editor.invalid.contains(field.key) {self.editor.update(form,field);}
        }
    }

    pub fn seed(&mut self, game_id: &str, form: GameSettings) {
        self.game_id = Some(game_id.to_string());
        self.form = Some(form.clone());
        self.saved = Some(form);
        self.loading = false;
        self.error = None;
        self.saving = false;
        self.save_error = None;
        self.warnings.clear();
        self.capture = None;
        self.sync_buffers();
    }

    pub fn set(&mut self,field:Field,value:&str) {
        if self.saving {return;}
        let Some(form)=self.form.as_mut() else {return};
        if field.key=="scene-mip" && value=="custom" {
            self.editor.custom_mip=true;
            let number=form.scene_feed_mip_bias.parse::<f32>().unwrap_or(-1.0);
            form.scene_feed_mip_bias=format!("{number:.2}");
            self.editor.fill(field.key,form.scene_feed_mip_bias.clone());
            return;
        }
        let custom=self.editor.custom_mip && field.key=="scene-mip" && matches!(field.control,Control::Number{..});
        self.assign(field,value);
        if let Some(form)=&self.form {
            if custom {self.editor.fill(field.key,form.scene_feed_mip_bias.clone());}
            else {self.editor.update(form,field);}
        }
    }

    fn assign(&mut self,field:Field,value:&str) {
        let Some(form)=self.form.as_mut() else {return};
        let old=(form.dlss_dynamic_low,form.dlss_dynamic_high);
        field.assign(form,value.trim());
        if field.key=="dlss-low" && old.1!=form.dlss_dynamic_high {
            self.editor.fill("dlss-high",form.dlss_dynamic_high.to_string());
        } else if field.key=="dlss-high" && old.0!=form.dlss_dynamic_low {
            self.editor.fill("dlss-low",form.dlss_dynamic_low.to_string());
        }
    }

    pub fn sync_form_from_buffers(&mut self) -> bool {
        if self.form.is_none() || self.saving {return false;}
        let mut changed=false;
        for &field in fields::all() {
            let Some(input)=self.editor.inputs.get(field.key) else {continue};
            if self.editor.typed.get(field.key)==Some(&input.text) {continue;}
            let value=input.text.clone();
            self.editor.typed.insert(field.key,value.clone());
            changed=true;
            let field=if field.key=="scene-mip" {field.mip_number()} else {field};
            if field.valid(&value) {
                self.editor.invalid.remove(field.key);
                self.assign(field,&value);
            } else {self.editor.invalid.insert(field.key);}
        }
        changed
    }

    pub fn reset_after_revert(&mut self) {
        self.sync_buffers();
        self.warnings.clear();
        self.save_error = None;
    }
}

pub fn load_settings(state: &mut UiState, game_id: &str) {
    let Some(game)=state.games.iter().find(|g|g.id==game_id) else {return};
    let folder=game.work_dir.clone();
    state.pending_intent=None;
    if matches!(state.panel,Some(super::state::Panel::Look(_))) {state.panel=None;}
    state.settings.presets.clear();
    state.settings.mod_source.reset();
    state.settings.presets_ticket=state.settings.presets_ticket.wrapping_add(1);
    state.settings.presets_loading=false;
    state.settings.presets_error=None;
    state.settings.preset_import.replace_text("");
    state.settings.preset_name.replace_text("");
    super::drafts::park(&mut state.settings,state.fixture_mode);
    state.settings.drafts.folder=folder.clone();
    state.settings.import.cancel();
    state.settings.ticket = state.settings.ticket.wrapping_add(1);
    let ticket = state.settings.ticket;
    state.settings.game_id = Some(game_id.to_string());
    state.settings.loading = true;
    state.settings.error = None;
    state.settings.form = None;
    state.settings.saved = None;
    state.settings.saving = false;
    state.settings.save_error = None;
    state.settings.presets_busy = None;
    state.settings.warnings.clear();
    state.settings.capture = None;
    if state.fixture_mode {
        super::drafts::restore_fixture(&mut state.settings,game_id,folder.into());
        return;
    }
    let Some(handle) = state.handle.clone() else { return };
    let gid = game_id.to_string();
    let _ = rune::task::spawn("read game settings", move || {
        let result = app_core::read_settings(&gid);
        handle.update_if(move |s: &mut UiState, tx: &mut Tx| {
            if s.settings.ticket != ticket || s.settings.game_id.as_deref() != Some(gid.as_str()) {
                return false;
            }
            tx.animated();
            s.settings.loading = false;
            match result {
                Ok((work,data,form))=>{
                    super::drafts::restore(&mut s.settings,&gid,work,data,form);
                    load_presets(s,&gid);
                }
                Err(error) => {
                    s.settings.error = Some(error);
                    s.settings.form = None;
                    s.settings.saved = None;
                }
            }
            true
        });
    });
}

pub fn load_presets(state: &mut UiState, game_id: &str) {
    if state.fixture_mode {
        return;
    }
    let Some(handle) = state.handle.clone() else { return };
    state.settings.presets_ticket = state.settings.presets_ticket.wrapping_add(1);
    let ticket = state.settings.presets_ticket;
    let gid = game_id.to_string();
    state.settings.presets_game = Some(gid.clone());
    state.settings.presets_loading = true;
    state.settings.presets_error = None;
    let target=state.settings.drafts.preset_target();
    let _ = rune::task::spawn("read DLSS 5 presets", move || {
        let result = target.checked(&gid).and_then(crate::dlss5::presets);
        handle.update_if(move |s: &mut UiState, _tx: &mut Tx| {
            if s.settings.presets_ticket != ticket || s.settings.presets_game.as_deref() != Some(gid.as_str()) {
                return false;
            }
            s.settings.presets_loading = false;
            match result {
                Ok(presets) => {
                    s.settings.presets = presets;
                    s.settings.presets_error = None;
                }
                Err(error) => {
                    s.settings.presets.clear();
                    s.settings.presets_error = Some(error);
                }
            }
            true
        });
    });
}

pub fn save_preset(state: &mut UiState) {
    if state.settings.presets_busy.is_some() {
        return;
    }
    let name = state.settings.preset_name.text.trim().to_string();
    let Some(form)=state.settings.form.clone() else {return};
    let ticket=state.settings.ticket;
    if name.is_empty() {
        return;
    }
    let (Some(handle), Some(game_id)) = (state.handle.clone(), state.settings.game_id.clone()) else { return };
    state.settings.presets_busy = Some("save".to_string());
    let target=state.settings.drafts.preset_target();
    let _ = rune::task::spawn("save DLSS 5 preset", move || {
        let result = target.checked(&game_id).and_then(|path|crate::dlss5::save_preset(path,&name,&form));
        handle.update_if(move |s: &mut UiState, tx: &mut Tx| {
            if s.settings.ticket!=ticket {return false;}
            s.settings.presets_busy = None;
            match result {
                Ok(preset) => {
                    s.settings.preset_name.replace_text("");
                    s.push_toast(tx, ToastTone::Ok, format!("Preset \"{}\" saved",preset.name));
                    load_presets(s, &game_id);
                }
                Err(error) => s.push_toast(tx, ToastTone::Error, format!("Could not save the preset: {error}")),
            }
            true
        });
    });
}

pub fn import_preset(state: &mut UiState) {
    if state.settings.presets_busy.is_some() {
        return;
    }
    let code = state.settings.preset_import.text.trim().to_string();
    let ticket=state.settings.ticket;
    if code.is_empty() {
        return;
    }
    let (Some(handle), Some(game_id)) = (state.handle.clone(), state.settings.game_id.clone()) else { return };
    state.settings.presets_busy = Some("import".to_string());
    let before=state.settings.form.clone();
    let target=state.settings.drafts.preset_target();
    let _ = rune::task::spawn("import DLSS 5 preset", move || {
        let result = target.checked(&game_id).and_then(|path|crate::dlss5::import(path,&code));
        handle.update_if(move |s: &mut UiState, tx: &mut Tx| {
            if s.settings.ticket!=ticket {return false;}
            s.settings.presets_busy = None;
            match result {
                Ok(preset) => {
                    s.settings.preset_import.replace_text("");
                    s.settings.sync_form_from_buffers();
                    if s.settings.form==before && !s.settings.saving && s.settings.editor.invalid.is_empty()
                        && s.settings.editor.presets && s.settings.editor.guide.is_none() && s.panel.is_none()
                        && s.tab==super::state::WorkspaceTab::Settings {
                        use_preset(s,tx,&code,&preset.name);
                    } else {
                        s.push_toast(tx,ToastTone::Info,format!("Saved {}. Your draft was left unchanged.",preset.name));
                    }
                    load_presets(s, &game_id);
                }
                Err(error) => s.push_toast(tx, ToastTone::Error, format!("Could not import that code: {error}")),
            }
            true
        });
    });
}

pub fn delete_preset(state: &mut UiState, name: String) {
    if state.settings.presets_busy.is_some() {
        return;
    }
    let (Some(handle), Some(game_id)) = (state.handle.clone(), state.settings.game_id.clone()) else { return };
    state.settings.presets_busy = Some(name.clone());
    let ticket=state.settings.ticket;
    let target=state.settings.drafts.preset_target();
    let _ = rune::task::spawn("delete DLSS 5 preset", move || {
        let result = target.checked(&game_id).and_then(|path|crate::dlss5::delete_preset(path,&name));
        handle.update_if(move |s: &mut UiState, tx: &mut Tx| {
            if s.settings.ticket!=ticket {return false;}
            s.settings.presets_busy = None;
            match result {
                Ok(()) => {
                    s.push_toast(tx, ToastTone::Ok, "Preset deleted");
                    load_presets(s, &game_id);
                }
                Err(error) => s.push_toast(tx, ToastTone::Error, format!("Could not delete the preset: {error}")),
            }
            true
        });
    });
}

pub fn import_mod_presets(state: &mut UiState,source:Option<String>) {
    if state.settings.presets_busy.is_some() {
        return;
    }
    let (Some(handle), Some(game_id)) = (state.handle.clone(), state.settings.game_id.clone()) else { return };
    state.settings.presets_busy = Some("mods".to_string());
    let ticket=state.settings.ticket;
    let target=state.settings.drafts.preset_target();
    let _ = rune::task::spawn("import DLSS 5 presets from other mods", move || {
        let result = target.import_mods(&game_id,source.as_deref());
        handle.update_if(move |s: &mut UiState, tx: &mut Tx| {
            if s.settings.ticket!=ticket {return false;}
            s.settings.presets_busy = None;
            match result {
                Ok(report) if !report.added.is_empty() => {
                    let mut message = format!("Imported {} preset{} from other mods: {}", report.added.len(), if report.added.len() == 1 { "" } else { "s" }, report.added.join(", "));
                    if report.skipped > 0 {
                        message.push_str(&format!("; {} already saved", report.skipped));
                    }
                    if report.full {
                        message.push_str("; the preset list is full");
                    }
                    s.push_toast(tx, ToastTone::Ok, message);
                    load_presets(s, &game_id);
                }
                Ok(report) if report.skipped > 0 => {
                    s.push_toast(tx, ToastTone::Info, format!("Those looks are already saved ({} preset{})", report.skipped, if report.skipped == 1 { "" } else { "s" }));
                }
                Ok(_) => {
                    s.push_toast(tx, ToastTone::Info, "No RenoDX DLSS, RenoDX DLSS5 or OptiScaler NR settings found beside the game executable");
                }
                Err(error) => {
                    if source.is_some() && s.panel.is_none() && s.settings.editor.presets && s.tab==super::state::WorkspaceTab::Settings {
                        s.settings.mod_source.error=Some(error);
                        s.panel=Some(super::state::Panel::Look(super::looks::Dialog::Mods));
                    } else {s.push_toast(tx, ToastTone::Error, format!("Could not import presets from other mods: {error}"));}
                }
            }
            true
        });
    });
}

pub(super) fn use_preset(s:&mut UiState,tx:&mut Tx,code:&str,name:&str) {
    if s.settings.saving || s.settings.game_id!=s.selected_id {return;}
    let Some(form)=s.settings.form.as_mut() else {return};
    match crate::dlss5::stage(form,code) {
        Ok(skipped)=>{
            for &field in fields::all().iter().filter(|f|f.section==Section::Look) {s.settings.editor.update(form,field);}
            s.settings.editor.select(Section::Look);
            let note=if skipped>0 {format!(" Skipped {skipped} unsupported settings.")} else {String::new()};
            s.push_toast(tx,ToastTone::Ok,format!("Loaded {name} into the draft.{note}"));
        }
        Err(error)=>s.push_toast(tx,ToastTone::Error,error),
    }
}

pub(super) fn export_look(s:&mut UiState,tx:&mut Tx) {
    if let Some(form)=&s.settings.form {
        tx.copy(crate::dlss5::draft_code(form,""));
        s.push_toast(tx,ToastTone::Ok,"Share code copied");
    }
}

pub(super) use super::drafts::apply as save_settings;

pub fn revert_settings(state: &mut UiState) {
    if let Some(saved) = state.settings.saved.clone() {
        state.settings.form = Some(saved);
        state.settings.reset_after_revert();
    }
}

pub fn dismiss_settings(state: &mut UiState) {
    state.settings.warnings.clear();
    state.settings.save_error = None;
}

pub fn begin_capture(state: &mut UiState, target: CaptureTarget) {
    if state.settings.saving {
        return;
    }
    state.settings.capture = Some(target);
    state.settings.capture_note = match state.settings.capture {
        Some(CaptureTarget::ToggleKey) => "Press one key for the menu hotkey, or Escape.".into(),
        _ => "Press a key or mouse 4/5, or Escape.".into(),
    };
}

pub fn cancel_capture(state: &mut UiState, note: &str) {
    if state.settings.capture.is_some() {
        state.settings.capture = None;
        state.settings.capture_note = note.to_string();
    }
}

pub(super) fn bind(state: &mut UiState, field: Field, value: &str) {
    let Some(form) = state.settings.form.as_ref() else {return};
    if let Some(other) = keys::conflict(form, field.key, value) {
        let label = if value.is_empty() {"Backspace".into()} else {keys::combo_label(value)};
        state.settings.capture_note = format!("{label} is assigned to {other}. Change that shortcut first or choose a different key.");
        state.panel = Some(super::state::Panel::ShortcutConflict(field.key));
    } else {
        state.settings.set(field, value);
        state.settings.capture_note.clear();
    }
    state.settings.capture = None;
}

fn set_capture(state: &mut UiState, code: u16, mods: rune::Mods) {
    let Some(target) = state.settings.capture.clone() else { return };
    if mods.logo {
        state.settings.capture_note = "Windows key combinations are reserved.".into();
        return;
    }
    let (key, value) = match &target {
        CaptureTarget::ToggleKey => ("toggle-key", code.to_string()),
        CaptureTarget::Keybind(action) => (action.as_str(), keys::keybind_value(code, mods)),
    };
    if let Some(field) = fields::all().iter().find(|f| f.key == key) {
        bind(state, *field, &value);
    }
}

pub fn capture_key(state: &mut UiState, event: &KeyEvent, tx: &Tx) -> bool {
    if state.settings.capture.is_none() {
        return false;
    }
    if event.key == Key::Escape {
        cancel_capture(state, "Capture cancelled.");
        return true;
    }
    if let Some(code) = keys::vk_from_event(event, tx) {
        set_capture(state, code, event.mods);
    }
    true
}

pub fn capture_button(state: &mut UiState, button: PointerButton, tx: &Tx) -> bool {
    if state.settings.capture.is_none() {
        return false;
    }
    match button {
        PointerButton::Back | PointerButton::Forward => {
            if let Some(CaptureTarget::Keybind(_)) = state.settings.capture {
                let code = if button == PointerButton::Back { 5 } else { 6 };
                set_capture(state, code, tx.mods());
            } else {
                cancel_capture(state, "Capture cancelled.");
            }
        }
        _ => {}
    }
    true
}

pub fn on_window_focus(state: &mut UiState, focused: bool, _tx: &mut Tx) {
    if !focused {
        state.picker=None;
        state.light=None;
        cancel_capture(state, "Capture cancelled by focus loss.");
    }
}
