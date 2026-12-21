use rune::{Key, KeyEvent, PointerButton, TextEdit, Tx};

use crate::app_core;
use crate::dlss5::PresetInfo;
use crate::model::GameSettings;

use super::keys;
use super::state::{ToastTone, UiState};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CaptureTarget {
    ToggleKey,
    Keybind(String),
    WizardToggleKey,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NumField {
    CustomFps,
    ReflexFps,
    XemfgTarget,
    Dlss5Overall,
    Dlss5Structure,
    Dlss5Tone,
    Dlss5Character,
    Dlss5Resolution,
    Dlss5Passes,
}

pub struct SettingsUi {
    pub game_id: Option<String>,
    pub form: Option<GameSettings>,
    pub saved: Option<GameSettings>,
    pub loading: bool,
    pub error: Option<String>,
    pub saving: bool,
    pub save_error: Option<String>,
    pub warnings: Vec<String>,
    pub ticket: u64,
    pub custom_fps: TextEdit,
    pub reflex_fps: TextEdit,
    pub xemfg_target: TextEdit,
    pub layout_scale: TextEdit,
    pub dlss5_overall: TextEdit,
    pub dlss5_structure: TextEdit,
    pub dlss5_tone: TextEdit,
    pub dlss5_character: TextEdit,
    pub dlss5_resolution: TextEdit,
    pub dlss5_passes: TextEdit,
    pub preset_name: TextEdit,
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
            game_id: None,
            form: None,
            saved: None,
            loading: false,
            error: None,
            saving: false,
            save_error: None,
            warnings: Vec::new(),
            ticket: 0,
            custom_fps: TextEdit::default(),
            reflex_fps: TextEdit::default(),
            xemfg_target: TextEdit::default(),
            layout_scale: TextEdit::default(),
            dlss5_overall: TextEdit::default(),
            dlss5_structure: TextEdit::default(),
            dlss5_tone: TextEdit::default(),
            dlss5_character: TextEdit::default(),
            dlss5_resolution: TextEdit::default(),
            dlss5_passes: TextEdit::default(),
            preset_name: TextEdit::default(),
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
            (Some(form), Some(saved)) => form != saved,
            _ => false,
        }
    }

    pub fn sync_buffers(&mut self) {
        let Some(form) = &self.form else { return };
        self.custom_fps
            .replace_text(form.dynamic_custom_target_frame_rate.to_string());
        self.reflex_fps
            .replace_text(form.reflex_frame_limit_fps.to_string());
        self.xemfg_target
            .replace_text(form.xemfg_target_fps.to_string());
        self.layout_scale.replace_text(form.layout_scale.clone());
        self.dlss5_overall
            .replace_text(format!("{}", form.dlss5_overall_intensity));
        self.dlss5_structure
            .replace_text(format!("{}", form.dlss5_structure_intensity));
        self.dlss5_tone
            .replace_text(format!("{}", form.dlss5_tone_intensity));
        self.dlss5_character
            .replace_text(format!("{}", form.dlss5_character_intensity));
        self.dlss5_resolution
            .replace_text(format!("{}", form.dlss5_resolution_scale));
        self.dlss5_passes
            .replace_text(form.dlss5_pass_count.to_string());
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

    pub fn sync_form_from_buffers(&mut self) {
        let Some(form) = &mut self.form else { return };
        if let Ok(value) = self.custom_fps.text.trim().parse::<u32>() {
            if (30..=1000).contains(&value) {
                form.dynamic_custom_target_frame_rate = value;
            }
        }
        if let Ok(value) = self.reflex_fps.text.trim().parse::<u32>() {
            if value <= 1000 {
                form.reflex_frame_limit_fps = value;
            }
        }
        if let Ok(value) = self.xemfg_target.text.trim().parse::<u32>() {
            if value <= 1000 {
                form.xemfg_target_fps = value;
            }
        }
        form.layout_scale = self.layout_scale.text.trim().to_string();
        if let Ok(value) = self.dlss5_overall.text.trim().parse::<f32>() {
            form.dlss5_overall_intensity = value.clamp(0.0, 1.0);
        }
        if let Ok(value) = self.dlss5_structure.text.trim().parse::<f32>() {
            form.dlss5_structure_intensity = value.clamp(0.0, 2.0);
        }
        if let Ok(value) = self.dlss5_tone.text.trim().parse::<f32>() {
            form.dlss5_tone_intensity = value.clamp(0.0, 2.0);
        }
        if let Ok(value) = self.dlss5_character.text.trim().parse::<f32>() {
            form.dlss5_character_intensity = value.clamp(-1.0, 2.0);
        }
        if let Ok(value) = self.dlss5_resolution.text.trim().parse::<f32>() {
            form.dlss5_resolution_scale = value.clamp(0.0, 200.0);
        }
        if let Ok(value) = self.dlss5_passes.text.trim().parse::<u32>() {
            form.dlss5_pass_count = value.clamp(1, 10);
        }
    }

    pub fn reset_after_revert(&mut self) {
        self.sync_buffers();
        self.warnings.clear();
        self.save_error = None;
    }
}

impl NumField {
    pub fn edit<'a>(self, ui: &'a SettingsUi) -> &'a TextEdit {
        match self {
            NumField::CustomFps => &ui.custom_fps,
            NumField::ReflexFps => &ui.reflex_fps,
            NumField::XemfgTarget => &ui.xemfg_target,
            NumField::Dlss5Overall => &ui.dlss5_overall,
            NumField::Dlss5Structure => &ui.dlss5_structure,
            NumField::Dlss5Tone => &ui.dlss5_tone,
            NumField::Dlss5Character => &ui.dlss5_character,
            NumField::Dlss5Resolution => &ui.dlss5_resolution,
            NumField::Dlss5Passes => &ui.dlss5_passes,
        }
    }

    pub fn edit_mut<'a>(self, ui: &'a mut SettingsUi) -> &'a mut TextEdit {
        match self {
            NumField::CustomFps => &mut ui.custom_fps,
            NumField::ReflexFps => &mut ui.reflex_fps,
            NumField::XemfgTarget => &mut ui.xemfg_target,
            NumField::Dlss5Overall => &mut ui.dlss5_overall,
            NumField::Dlss5Structure => &mut ui.dlss5_structure,
            NumField::Dlss5Tone => &mut ui.dlss5_tone,
            NumField::Dlss5Character => &mut ui.dlss5_character,
            NumField::Dlss5Resolution => &mut ui.dlss5_resolution,
            NumField::Dlss5Passes => &mut ui.dlss5_passes,
        }
    }
}

pub fn load_settings(state: &mut UiState, game_id: &str) {
    if state.fixture_mode {
        return;
    }
    let Some(handle) = state.handle.clone() else { return };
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
    load_presets(state, game_id);
    let gid = game_id.to_string();
    let _ = rune::task::spawn("read game settings", move || {
        let result = app_core::read_settings(gid.clone());
        handle.update_if(move |s: &mut UiState, _tx: &mut Tx| {
            if s.settings.ticket != ticket || s.settings.game_id.as_deref() != Some(gid.as_str()) {
                return false;
            }
            s.settings.loading = false;
            match result {
                Ok(form) => {
                    s.settings.form = Some(form.clone());
                    s.settings.saved = Some(form);
                    s.settings.error = None;
                    s.settings.sync_buffers();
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

pub fn apply_number_edit(state: &mut UiState) {
    state.settings.sync_form_from_buffers();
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
    let _ = rune::task::spawn("read DLSS 5 presets", move || {
        let result = app_core::dlss5_presets(gid.clone());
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
    if name.is_empty() {
        return;
    }
    let (Some(handle), Some(game_id)) = (state.handle.clone(), state.settings.game_id.clone()) else { return };
    state.settings.presets_busy = Some("save".to_string());
    let _ = rune::task::spawn("save DLSS 5 preset", move || {
        let result = app_core::dlss5_save_preset(game_id.clone(), name.clone());
        handle.update_if(move |s: &mut UiState, tx: &mut Tx| {
            s.settings.presets_busy = None;
            match result {
                Ok(_) => {
                    s.settings.preset_name.replace_text("");
                    s.push_toast(tx, ToastTone::Ok, format!("Preset \"{name}\" saved"));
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
    if code.is_empty() {
        return;
    }
    let (Some(handle), Some(game_id)) = (state.handle.clone(), state.settings.game_id.clone()) else { return };
    state.settings.presets_busy = Some("import".to_string());
    let _ = rune::task::spawn("import DLSS 5 preset", move || {
        let result = app_core::dlss5_import(game_id.clone(), code.clone());
        handle.update_if(move |s: &mut UiState, tx: &mut Tx| {
            s.settings.presets_busy = None;
            match result {
                Ok(preset) => {
                    s.settings.preset_import.replace_text("");
                    s.push_toast(tx, ToastTone::Ok, format!("Imported \"{}\"", preset.name));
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
    let _ = rune::task::spawn("delete DLSS 5 preset", move || {
        let result = app_core::dlss5_delete_preset(game_id.clone(), name.clone());
        handle.update_if(move |s: &mut UiState, tx: &mut Tx| {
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

pub fn import_mod_presets(state: &mut UiState) {
    if state.settings.presets_busy.is_some() {
        return;
    }
    let (Some(handle), Some(game_id)) = (state.handle.clone(), state.settings.game_id.clone()) else { return };
    state.settings.presets_busy = Some("mods".to_string());
    let _ = rune::task::spawn("import DLSS 5 presets from other mods", move || {
        let result = app_core::dlss5_import_from_mods(game_id.clone());
        handle.update_if(move |s: &mut UiState, tx: &mut Tx| {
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
                Err(error) => s.push_toast(tx, ToastTone::Error, format!("Could not import presets from other mods: {error}")),
            }
            true
        });
    });
}

pub fn use_preset(state: &mut UiState, name: String) {
    if state.settings.presets_busy.is_some() || state.settings.saving || state.settings.dirty() {
        return;
    }
    let (Some(handle), Some(game_id)) = (state.handle.clone(), state.settings.game_id.clone()) else { return };
    let ticket = state.settings.ticket;
    state.settings.presets_busy = Some(format!("use:{name}"));
    let _ = rune::task::spawn("use DLSS 5 preset", move || {
        let result = app_core::dlss5_use_preset(game_id.clone(), name.clone());
        let refreshed = result.as_ref().ok().map(|_| app_core::read_settings(game_id.clone()));
        handle.update_if(move |s: &mut UiState, tx: &mut Tx| {
            if s.settings.ticket != ticket || s.settings.game_id.as_deref() != Some(game_id.as_str()) {
                return false;
            }
            s.settings.presets_busy = None;
            match result {
                Ok(preset) => match refreshed {
                    Some(Ok(form)) => {
                        s.settings.form = Some(form.clone());
                        s.settings.saved = Some(form);
                        s.settings.error = None;
                        s.settings.save_error = None;
                        s.settings.warnings.clear();
                        s.settings.sync_buffers();
                        s.push_toast(tx, ToastTone::Ok, format!("Using preset \"{}\"", preset.name));
                    }
                    Some(Err(error)) => s.push_toast(tx, ToastTone::Warn, format!("Preset applied, but the settings could not be reloaded: {error}")),
                    None => {}
                },
                Err(error) => s.push_toast(tx, ToastTone::Error, format!("Could not use that preset: {error}")),
            }
            true
        });
    });
}

pub fn export_look(state: &mut UiState) {
    if state.settings.presets_busy.is_some() {
        return;
    }
    let (Some(handle), Some(game_id)) = (state.handle.clone(), state.settings.game_id.clone()) else { return };
    state.settings.presets_busy = Some("export".to_string());
    let _ = rune::task::spawn("export DLSS 5 look", move || {
        let result = app_core::dlss5_export_code(game_id.clone());
        handle.update_if(move |s: &mut UiState, tx: &mut Tx| {
            s.settings.presets_busy = None;
            match result {
                Ok(code) => {
                    tx.copy(code);
                    s.push_toast(tx, ToastTone::Ok, "Current look copied to the clipboard");
                }
                Err(error) => s.push_toast(tx, ToastTone::Error, format!("Could not export the current look: {error}")),
            }
            true
        });
    });
}

pub fn save_settings(state: &mut UiState) {
    if state.settings.saving {
        return;
    }
    let Some(handle) = state.handle.clone() else { return };
    let Some(game_id) = state.settings.game_id.clone() else { return };
    state.settings.saving = true;
    state.settings.save_error = None;
    state.settings.sync_form_from_buffers();
    let Some(form) = state.settings.form.clone() else { return };
    let submit = form;
    let gid = game_id.clone();
    let _ = rune::task::spawn("save game settings", move || {
        let result = app_core::write_settings(gid.clone(), submit.clone());
        handle.update_if(move |s: &mut UiState, tx: &mut Tx| {
            if s.settings.game_id.as_deref() != Some(gid.as_str()) {
                return false;
            }
            s.settings.saving = false;
            match result {
                Ok(result) if result.ok => {
                    s.settings.saved = Some(submit.clone());
                    s.settings.warnings = result.warnings;
                    s.settings.save_error = None;
                    if s.settings.warnings.is_empty() {
                        s.push_toast(tx, ToastTone::Ok, "Settings applied");
                    } else {
                        s.push_toast(tx, ToastTone::Warn, "Saved, with warnings to check");
                    }
                }
                Ok(_) => {
                    let message = "The mod refused these settings, so nothing was written.".to_string();
                    s.settings.save_error = Some(message);
                    s.push_toast(tx, ToastTone::Error, "The mod refused these settings");
                }
                Err(error) => {
                    s.settings.save_error = Some(error.clone());
                    s.push_toast(tx, ToastTone::Error, format!("Settings were not saved: {error}"));
                }
            }
            true
        });
    });
}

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
        Some(CaptureTarget::ToggleKey) | Some(CaptureTarget::WizardToggleKey) => "Press one key for the menu hotkey, or Escape.".into(),
        _ => "Press a key or mouse 4/5, or Escape.".into(),
    };
}

pub fn cancel_capture(state: &mut UiState, note: &str) {
    if state.settings.capture.is_some() {
        state.settings.capture = None;
        state.settings.capture_note = note.to_string();
    }
}

fn set_capture(state: &mut UiState, code: u16, mods: rune::Mods) {
    let Some(target) = state.settings.capture.clone() else { return };
    if mods.logo {
        state.settings.capture_note = "Windows-key chords are not captured.".into();
        return;
    }
    match target {
        CaptureTarget::ToggleKey => {
            if let Some(form) = &mut state.settings.form {
                form.toggle_key = code.to_string();
            }
            state.settings.capture_note = format!("Menu hotkey captured as {}.", keys::vk_label(&code.to_string()));
        }
        CaptureTarget::Keybind(action) => {
            if let Some(form) = &mut state.settings.form {
                form.keybinds.insert(action, keys::keybind_value(code, mods));
            }
            state.settings.capture_note = "Keybind captured.".into();
        }
        CaptureTarget::WizardToggleKey => {
            if let Some(wizard) = &mut state.wizard {
                if let Some(draft) = &mut wizard.draft {
                    draft.toggle_key = code.to_string();
                }
            }
            state.settings.capture_note = format!("Menu hotkey captured as {}.", keys::vk_label(&code.to_string()));
        }
    }
    state.settings.capture = None;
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
        cancel_capture(state, "Capture cancelled by focus loss.");
    }
}
