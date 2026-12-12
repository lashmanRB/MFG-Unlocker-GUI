use rune::{TextEdit, Tx};

use crate::app_core;
use crate::model::GameSettings;

use super::state::{ToastTone, UiState};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WizardStep {
    Mode,
    Multiplier,
    Target,
    Preset,
    Pacing,
    Image,
    Menu,
    Compat,
    Debug,
    Summary,
}

pub struct WizardUi {
    pub game_id: String,
    pub game_name: String,
    pub draft: Option<GameSettings>,
    pub loading: bool,
    pub error: Option<String>,
    pub step: WizardStep,
    pub saving: bool,
    pub ticket: u64,
    pub custom_fps: TextEdit,
    pub reflex_fps: TextEdit,
    pub layout_scale: TextEdit,
}

impl WizardStep {
    pub fn short(self) -> &'static str {
        match self {
            WizardStep::Mode => "Mode",
            WizardStep::Multiplier => "Multiplier",
            WizardStep::Target => "Target",
            WizardStep::Preset => "Preset",
            WizardStep::Pacing => "Pacing",
            WizardStep::Image => "Image models",
            WizardStep::Menu => "In-game menu",
            WizardStep::Compat => "Compatibility",
            WizardStep::Debug => "Diagnostics",
            WizardStep::Summary => "Review",
        }
    }

    pub fn icon(self) -> &'static str {
        use super::icons;
        match self {
            WizardStep::Mode => icons::GAUGE,
            WizardStep::Multiplier => icons::LAYERS,
            WizardStep::Target => icons::CROSSHAIR,
            WizardStep::Preset => icons::CPU,
            WizardStep::Pacing => icons::ACTIVITY,
            WizardStep::Image => icons::CONTRAST,
            WizardStep::Menu => icons::KEYBOARD,
            WizardStep::Compat => icons::WRENCH,
            WizardStep::Debug => icons::BUG,
            WizardStep::Summary => icons::CLIPBOARDCHECK,
        }
    }

    pub fn question(self) -> &'static str {
        match self {
            WizardStep::Mode => "How should the multiplier be chosen?",
            WizardStep::Multiplier => "How many generated frames per real frame?",
            WizardStep::Target => "What frame rate should it aim for?",
            WizardStep::Preset => "Which Frame Generation preset?",
            WizardStep::Pacing => "How should frame pacing be handled?",
            WizardStep::Image => "Which DLSS image models?",
            WizardStep::Menu => "What should the in-game menu do?",
            WizardStep::Compat => "Any compatibility switches?",
            WizardStep::Debug => "Extra diagnostics logging?",
            WizardStep::Summary => "Review before writing",
        }
    }

    pub fn intro(self) -> &'static str {
        match self {
            WizardStep::Mode => "The one setting that really changes how the game feels.",
            WizardStep::Multiplier => "2x is the game's own rate. Higher multiplies more and asks more of the card.",
            WizardStep::Target => "Dynamic mode shifts between multipliers to hold this number.",
            WizardStep::Preset => "NVIDIA's frame synthesis models. The game's own choice is usually right.",
            WizardStep::Pacing => "Where the generated frames meet the display.",
            WizardStep::Image => "These change picture quality rather than performance.",
            WizardStep::Menu => "Backspace opens the mod's own menu while the game runs.",
            WizardStep::Compat => "Both only do anything on RTX 30 cards. Leave them unless you are on one.",
            WizardStep::Debug => "Written to the mod's log for bug reports. Off is right while playing.",
            WizardStep::Summary => "These values go to the mod's MFG-Unlocker folder beside the game executable.",
        }
    }
}

pub fn visible_steps(draft: &GameSettings) -> Vec<WizardStep> {
    let mut steps = vec![WizardStep::Mode];
    if draft.mode == "fixed" {
        steps.push(WizardStep::Multiplier);
    }
    if draft.mode == "dynamic" {
        steps.push(WizardStep::Target);
    }
    steps.extend_from_slice(&[
        WizardStep::Preset,
        WizardStep::Pacing,
        WizardStep::Image,
        WizardStep::Menu,
        WizardStep::Compat,
        WizardStep::Debug,
        WizardStep::Summary,
    ]);
    steps
}

pub fn sync_buffers(wizard: &mut WizardUi) {
    let Some(draft) = &wizard.draft else { return };
    wizard
        .custom_fps
        .replace_text(draft.dynamic_custom_target_frame_rate.to_string());
    wizard
        .reflex_fps
        .replace_text(draft.reflex_frame_limit_fps.to_string());
    wizard.layout_scale.replace_text(draft.layout_scale.clone());
}

pub fn parse_buffers(wizard: &mut WizardUi) {
    let Some(draft) = &mut wizard.draft else { return };
    if let Ok(value) = wizard.custom_fps.text.trim().parse::<u32>() {
        if (30..=1000).contains(&value) {
            draft.dynamic_custom_target_frame_rate = value;
        }
    }
    if let Ok(value) = wizard.reflex_fps.text.trim().parse::<u32>() {
        if value <= 1000 {
            draft.reflex_frame_limit_fps = value;
        }
    }
    draft.layout_scale = wizard.layout_scale.text.trim().to_string();
}

pub fn open(state: &mut UiState) {
    let Some(game) = state.selected_game() else { return };
    let game_id = game.id.clone();
    let game_name = game.name.clone();
    state.wizard_ticket = state.wizard_ticket.wrapping_add(1);
    let ticket = state.wizard_ticket;
    state.wizard = Some(WizardUi {
        game_id: game_id.clone(),
        game_name,
        draft: None,
        loading: true,
        error: None,
        step: WizardStep::Mode,
        saving: false,
        ticket,
        custom_fps: TextEdit::default(),
        reflex_fps: TextEdit::default(),
        layout_scale: TextEdit::default(),
    });
    if state.fixture_mode {
        return;
    }
    let Some(handle) = state.handle.clone() else { return };
    let _ = rune::task::spawn("read wizard settings", move || {
        let result = app_core::read_settings(game_id.clone());
        handle.update_if(move |s: &mut UiState, _tx: &mut Tx| {
            let Some(wizard) = s.wizard.as_mut() else { return false };
            if wizard.ticket != ticket {
                return false;
            }
            wizard.loading = false;
            match result {
                Ok(draft) => {
                    wizard.draft = Some(draft);
                    wizard.error = None;
                    sync_buffers(wizard);
                }
                Err(error) => {
                    wizard.draft = None;
                    wizard.error = Some(error);
                }
            }
            true
        });
    });
}

pub fn close(state: &mut UiState) {
    if state.wizard.as_ref().is_some_and(|wizard| !wizard.saving) {
        state.wizard = None;
    }
}

fn step_list(wizard: &WizardUi) -> Vec<WizardStep> {
    wizard
        .draft
        .as_ref()
        .map(visible_steps)
        .unwrap_or_else(|| visible_steps(&GameSettings::default()))
}

pub fn current_index(wizard: &WizardUi) -> (Vec<WizardStep>, usize) {
    let steps = step_list(wizard);
    let index = steps.iter().position(|step| *step == wizard.step).unwrap_or(0);
    (steps, index)
}

pub fn go(state: &mut UiState, step: WizardStep) {
    if let Some(wizard) = &mut state.wizard {
        if !wizard.saving {
            parse_buffers(wizard);
            wizard.step = step;
        }
    }
}

pub fn next(state: &mut UiState) {
    let Some(wizard) = &mut state.wizard else { return };
    let (steps, index) = current_index(wizard);
    if index + 1 < steps.len() {
        parse_buffers(wizard);
        wizard.step = steps[index + 1];
    }
}

pub fn back(state: &mut UiState) {
    let Some(wizard) = &mut state.wizard else { return };
    let (steps, index) = current_index(wizard);
    if index > 0 {
        parse_buffers(wizard);
        wizard.step = steps[index - 1];
    }
}

pub fn reset_to_recommended(state: &mut UiState, tx: &mut Tx) {
    let Some(wizard) = &mut state.wizard else { return };
    let Some(draft) = &mut wizard.draft else { return };
    draft.mode = "follow".to_string();
    draft.multiplier = 2;
    draft.dynamic_lock_to_refresh_rate = true;
    draft.dynamic_custom_target_frame_rate = 120;
    draft.dlssg_preset = 0;
    draft.vsync_mode = 0;
    draft.reflex_frame_limit_fps = 0;
    draft.dlss_sr_preset = 0;
    draft.dlss_rr_preset = 0;
    draft.language = "auto".to_string();
    draft.toggle_key.clear();
    draft.pinned_fps = false;
    draft.layout_scale.clear();
    draft.rtx30_flip_metering = None;
    draft.gpu_name_override = false;
    draft.interval_logging = false;
    draft.generated_only_debug = false;
    wizard.step = WizardStep::Mode;
    sync_buffers(wizard);
    state.push_toast(tx, ToastTone::Ok, "Everything is back to the recommended values");
}

pub fn save(state: &mut UiState) {
    let Some(wizard) = &mut state.wizard else { return };
    if wizard.saving {
        return;
    }
    parse_buffers(wizard);
    let Some(draft) = wizard.draft.clone() else { return };
    let game_id = wizard.game_id.clone();
    let game_name = wizard.game_name.clone();
    wizard.saving = true;
    let Some(handle) = state.handle.clone() else { return };
    let ticket = wizard.ticket;
    let _ = rune::task::spawn("save wizard settings", move || {
        let result = app_core::write_settings(game_id.clone(), draft);
        handle.update_if(move |s: &mut UiState, tx: &mut Tx| {
            if !s.wizard.as_ref().is_some_and(|wizard| wizard.ticket == ticket) {
                return false;
            }
            match result {
                Ok(result) => {
                    s.wizard = None;
                    super::settings_state::load_settings(s, &game_id);
                    if let Some(warning) = result.warnings.first() {
                        s.push_toast(tx, ToastTone::Warn, warning.clone());
                    } else {
                        s.push_toast(tx, ToastTone::Ok, format!("Settings saved for {game_name}"));
                    }
                }
                Err(error) => {
                    if let Some(wizard) = &mut s.wizard {
                        wizard.saving = false;
                    }
                    s.push_toast(tx, ToastTone::Error, format!("Settings were not saved: {error}"));
                }
            }
            true
        });
    });
}
