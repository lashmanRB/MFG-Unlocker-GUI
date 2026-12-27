use rune::Tx;
use crate::model::GameSettings;
use super::fields::{self,Field,Section};
use super::state::{UiState,WorkspaceTab};
use super::{drafts,settings_controls};

#[derive(Clone,Copy,std::fmt::Debug,PartialEq,Eq)]
pub(super) enum WizardStep {
    Mode, Multiplier, Target, Preset, Pacing, Quality, Image, Menu, Compat, Debug, Summary,
}
use WizardStep::{Mode,Multiplier,Target,Preset,Pacing,Quality,Image,Menu,Compat,Debug,Summary};

pub(super) struct WizardUi {
    pub step: WizardStep,
    before: GameSettings,
    section: Section,
    review: bool,
    presets: bool,
}

const STEPS:[WizardStep;11]=[Mode,Multiplier,Target,Preset,Pacing,Quality,Image,Menu,Compat,Debug,Summary];

impl WizardStep {
    pub(super) fn title(self) -> &'static str {
        match self {
            Mode=>"Mode", Multiplier=>"Multiplier", Target=>"Target", Preset=>"Preset", Pacing=>"Pacing",
            Quality=>"DLSS quality", Image=>"Image models", Menu=>"In-game menu", Compat=>"Compatibility",
            Debug=>"Diagnostics", Summary=>"Review",
        }
    }

    pub(super) fn copy(self) -> (&'static str,&'static str) {
        match self {
            Mode=>("Who chooses the multiplier?","Use the game setting, hold a fixed multiplier or let DLSS-G aim for a target frame rate."),
            Multiplier=>("How many frames should appear?","The multiplier includes the original frame. At 3x, each rendered frame gets two generated frames."),
            Target=>("What frame rate should it aim for?","Dynamic adjusts the multiplier to stay near the target."),
            Preset=>("Which DLSS-G preset?","Use the game or driver default unless you want to test a specific generation model."),
            Pacing=>("How should frames reach the display?","Sync affects tearing. The Reflex limit caps the frame rate outside Dynamic mode."),
            Quality=>("What resolution should DLSS use?","For native DLSS, choose a fixed mode, enter a percentage or target a frame rate. Games without DLSS use Scene feed instead."),
            Image=>("Choose DLSS image models","Super Resolution supports DirectX 11 and 12. Ray Reconstruction requires DirectX 12 without OptiScaler."),
            Menu=>("Set up the in-game menu","Backspace opens the menu unless you assign another key."),
            Compat=>("Check GPU compatibility","Leave these at their defaults unless you need an override."),
            Debug=>("Do you need extra diagnostics?","These switches help investigate timing or rendering issues."),
            Summary=>("Review your settings","Select a row to edit it. Apply when the profile is ready."),
        }
    }

    fn keys(self) -> &'static [&'static str] {
        match self {
            Mode=>&["mode"], Multiplier=>&["multiplier"], Target=>&["lock-refresh","custom-fps","dynamic-max"],
            Preset=>&["dlssg"], Pacing=>&["vsync","reflex"],
            Quality=>&["dlss-quality","dlss-percent","dlss-low","dlss-high","lock-refresh","custom-fps","xemfg-target"],
            Image=>&["dlss-sr","dlss-rr"], Menu=>&["language","toggle-key","pinned-fps","layout"],
            Compat=>&["flip","gpu-name"], Debug=>&["interval-logging","generated-debug"], Summary=>&[],
        }
    }

    pub(super) fn fields(self) -> impl Iterator<Item=Field> {
        self.keys().iter().filter_map(|key|fields::all().iter().find(|f|f.key==*key).copied())
    }

    pub(super) fn shows(self,f:&GameSettings,field:Field) -> bool {
        if !self.keys().contains(&field.key) {return false;}
        if self==Quality {
            let xe=f.xemfg_standalone && f.xemfg_dynamic;
            return match field.key {
                "dlss-percent"=>f.dlss_quality==6,
                "dlss-low"|"dlss-high"=>f.dlss_quality==7,
                "lock-refresh"|"custom-fps"=>f.dlss_quality==7 && !xe,
                "xemfg-target"=>f.dlss_quality==7 && xe,
                _=>true,
            };
        }
        !settings_controls::hidden(f,field)
    }
}

pub(super) fn visible_steps(form:&GameSettings) -> Vec<WizardStep> {
    STEPS.into_iter().filter(|step|match step {
        Multiplier=>form.mode=="fixed", Target=>form.mode=="dynamic", _=>true,
    }).collect()
}

pub(super) fn open(s:&mut UiState) {
    let ui=&mut s.settings;
    if ui.saving || ui.game_id!=s.selected_id {return;}
    s.panel=None;
    s.tab=WorkspaceTab::Settings;
    if ui.editor.guide.is_some() {return;}
    ui.sync_form_from_buffers();
    let Some(before)=ui.form.clone() else {return};
    let editor=&mut ui.editor;
    if let Some(field)=fields::all().iter().find(|f|editor.invalid.contains(f.key)) {
        editor.select(field.section);
        editor.search.replace_text(field.label);
        return;
    }
    editor.guide=Some(WizardUi{step:Mode,before,section:editor.section,review:editor.review,presets:editor.presets});
    editor.select(Section::Frames);
}

pub(super) fn close(s:&mut UiState) {
    let ui=&mut s.settings;
    if ui.saving {return;}
    if let Some(guide)=ui.editor.guide.take() {
        ui.form=Some(guide.before);
        ui.editor.select(guide.section);
        ui.editor.review=guide.review;
        ui.editor.presets=guide.presets;
        ui.capture=None;
        ui.reset_after_revert();
    }
}

pub(super) fn go(s:&mut UiState,step:WizardStep) {
    let ui=&mut s.settings;
    if ui.saving {return;}
    ui.sync_form_from_buffers();
    if let Some(guide)=&mut ui.editor.guide {
        guide.step=step;
        ui.editor.help=None;
        ui.capture=None;
    }
}

pub(super) fn reset(s:&mut UiState) {
    if s.settings.saving {return;}
    let defaults=GameSettings::default();
    for field in STEPS.into_iter().flat_map(WizardStep::fields) {
        s.settings.set(field,&field.raw(&defaults));
    }
    go(s,Mode);
}

pub(super) fn advance(s:&mut UiState,tx:&mut Tx,forward:bool) {
    let ui=&mut s.settings;
    if ui.saving {return;}
    ui.sync_form_from_buffers();
    let (Some(guide),Some(form))=(&ui.editor.guide,&ui.form) else {return};
    let steps=visible_steps(form);
    let Some(index)=steps.iter().position(|&step|step==guide.step) else {return};
    if forward {
        if let Some(field)=fields::all().iter().find(|f|ui.editor.invalid.contains(f.key)) {
            if let Some(&step)=steps.iter().find(|step|step.keys().contains(&field.key)) {go(s,step);}
            tx.scroll_key_to(format!("row-{}",field.key),40.0);
            return;
        }
        if let Some(&step)=steps.get(index+1) {go(s,step);}
        else if ui.dirty() {drafts::apply(s,tx);}
        else {ui.editor.guide=None;drafts::overview(s,tx);}
    } else if index==0 {close(s);}
    else {go(s,steps[index-1]);}
}
