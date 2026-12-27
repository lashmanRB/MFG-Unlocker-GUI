use rune::{col,el,hairline,row,text,text_input,El,FileDialogOptions,TextEdit,Tx};
use crate::{dlss5,model::GameSettings};
use super::settings_view::{action,block,notice};
use super::state::{Panel,UiState};
use super::{icons,settings_state,widgets};
use super::theme::{bg,danger,ink,line,line_strong,muted,soft,BODY,BODY_MED,SMALL};
use widgets::ButtonKind::{Danger,Ghost,Primary,Secondary};

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) enum Dialog { Save, Code, Mods, Delete(usize), Replace(Option<usize>) }
use Dialog::{Save,Code,Mods,Delete,Replace};

#[derive(Default)]
pub(super) struct Source {
    pub text:TextEdit,
    pub error:Option<String>,
    ticket:u64,
    reading:bool,
}

impl Source {
    pub(super) fn reset(&mut self) {
        self.ticket=self.ticket.wrapping_add(1);
        self.reading=false;
        self.error=None;
        self.text.replace_text("");
    }
}

fn choose_files(s:&mut UiState,tx:&mut Tx) {
    if s.fixture_mode {return;}
    let source=&mut s.settings.mod_source;
    source.ticket=source.ticket.wrapping_add(1);
    source.error=None;
    let ticket=source.ticket;
    let options=FileDialogOptions{title:"Read mod INIs".into(),add_to_recent:false,..FileDialogOptions::default()}
        .filter("ReShade.ini or OptiScaler.ini",&["ini"]);
    tx.open_files(options,move |s:&mut UiState,answer,_| {
        let source=&mut s.settings.mod_source;
        if source.ticket!=ticket || s.panel!=Some(Panel::Look(Mods)) {return;}
        let paths=match answer {
            Ok(Some(paths))=>paths,
            Ok(None)=>return,
            Err(error)=>{source.error=Some(error.to_string());return;}
        };
        let Some(handle)=s.handle.clone() else {return};
        source.reading=true;
        let task=rune::task::spawn("Read mod INIs",move || {
            let result=dlss5::read_mod_files(&paths);
            handle.update_if(move |s:&mut UiState,_:&mut Tx| {
                let source=&mut s.settings.mod_source;
                if source.ticket!=ticket || s.panel!=Some(Panel::Look(Mods)) {return false;}
                source.reading=false;
                match result {
                    Ok(text)=>source.text.replace_text(text),
                    Err(error)=>source.error=Some(error),
                }
                true
            });
        });
        if let Err(error)=task {source.reading=false;source.error=Some(error.to_string());}
    });
}

impl Dialog {
    pub(super) fn title(self) -> &'static str {
        match self {Save=>"Save current look",Code=>"Import a share code",Mods=>"From mods",Delete(_)=>"Delete preset?",Replace(_)=>"Replace draft look?"}
    }
}

fn open(s:&mut UiState,dialog:Dialog) {
    s.settings.mod_source.reset();
    s.settings.sync_form_from_buffers();
    s.settings.preset_import.replace_text("");
    s.settings.preset_name.replace_text("");
    let next=if dialog==Code && s.settings.dirty() {Replace(None)} else {dialog};
    s.panel=Some(Panel::Look(next));
}

fn load(s:&mut UiState,tx:&mut Tx,index:usize) {
    if let Some(preset)=s.settings.presets.get(index).cloned() {
        settings_state::use_preset(s,tx,&preset.code,&preset.name);
    }
}

fn description(code:&str) -> Result<String,String> {
    let mut profile=GameSettings::default();
    dlss5::stage(&mut profile,code)?;
    let model=match profile.dlss5_model {1=>"B",2=>"C",_=>"A"};
    let amount=(profile.dlss5_overall_intensity*1000.0).round()/1000.0;
    Ok(format!("Model {model} / {amount} intensity"))
}

pub(super) fn list(s:&UiState) -> El {
    let ui=&s.settings;
    let busy=ui.presets_busy.is_some() || ui.saving || ui.presets_loading;
    let invalid=!ui.editor.invalid.is_empty();
    let mut actions=row().w_full().gap(8.0).flex_wrap();
    for (key,label,icon,dialog) in [("look-save","Save look",icons::PLUS,Save),("look-code","Import code",icons::DOWNLOAD,Code),("dlss5-from-mods","From mods",icons::FOLDEROPEN,Mods)] {
        actions=actions.child(widgets::button_with_icon(key,label,Secondary,false,busy || invalid && dialog!=Mods,Some(icons::glyph(icon,16.0,soft())))
            .h(38.0).on_press(move |s:&mut UiState|open(s,dialog)));
    }
    actions=actions.child(widgets::button_with_icon("dlss5-export","Export current look",Secondary,false,busy||invalid,Some(icons::glyph(icons::COPY,16.0,soft())))
        .h(38.0).on_press(settings_state::export_look));
    let mut body=col().w_full().gap(12.0).child(actions)
        .child(text(format!("Saved looks ({}/64)",ui.presets.len())).font(BODY_MED).color(soft()));
    if ui.presets_loading {return body.child(notice("Reading presets..."));}
    if let Some(error)=&ui.presets_error {body=body.child(notice(error.clone()));}
    if ui.presets.is_empty() {return body.child(notice("No presets saved for this game. Save the draft, paste a share code or import settings from another mod."));}
    let mut list=block();
    for (index,preset) in ui.presets.iter().enumerate() {
        let code=preset.code.clone();
        if index>0 {list=list.child(hairline(line()).w_full());}
        let detail=description(&code).unwrap_or_else(|error|error);
        list=list.child(row().key(format!("preset-{index}")).w_full().items_center().gap(8.0).py(12.0).flex_wrap()
            .child(col().grow(1.0).shrink().min_w(130.0).gap(4.0)
                .child(text(&preset.name).font(BODY_MED).color(ink()).wrap().w_full())
                .child(text(detail).font(BODY).color(muted()).wrap().w_full()))
            .child(widgets::button_with_icon(format!("preset-use-{index}"),"Use",Secondary,false,busy,Some(icons::glyph(icons::CHECK,15.0,soft())))
                .on_press(move |s:&mut UiState,tx:&mut Tx|if s.settings.dirty() {open(s,Replace(Some(index)));} else {load(s,tx,index);}))
            .child(widgets::button_with_icon(format!("preset-copy-{index}"),"Copy code",Ghost,true,busy,Some(icons::glyph(icons::COPY,15.0,muted())))
                .on_press(move |s:&mut UiState,tx:&mut Tx|{tx.copy(code.clone());s.push_toast(tx,super::state::ToastTone::Ok,"Share code copied");}))
            .child(action(format!("preset-delete-{index}"),format!("Delete {}",preset.name)).disabled(busy).size(32.0,32.0).center()
                .child(icons::glyph(icons::TRASH,17.0,danger())).on_press(move |s:&mut UiState|open(s,Delete(index)))));
    }
    body.child(list).child(notice("Use loads a look into the draft and turns on DLSS 5."))
}

pub(super) fn dialog(s:&UiState,mode:Dialog) -> El {
    let ui=&s.settings;
    let mut body=col().w_full().gap(14.0);
    if let Some(game)=s.selected_game() {body=body.child(text(&game.name).font(BODY_MED).color(ink()).truncate());}
    let mut disabled=ui.presets_busy.is_some() || ui.saving;
    let info=match mode {
        Save=>"Save the current draft as a preset for this game. Names can use up to 48 UTF-8 bytes.".to_owned(),
        Code=>"Paste a DLSS5- code or a message containing it. The imported look will be saved here and loaded into your draft.".to_owned(),
        Mods=>"Paste the relevant RenoDX sections of ReShade.ini or the DlssNr section of OptiScaler.ini. Duplicate looks are skipped. The current look stays the same.".to_owned(),
        Delete(i)=>format!("Remove \"{}\" from this game's preset list? The current look will stay the same.",ui.presets.get(i).map_or("",|p|&p.name)),
        Replace(_)=>"The new look will replace unsaved DLSS 5 values. Other settings will stay in your draft.".to_owned(),
    };
    body=body.child(text(info).font(BODY.lh(20.0)).color(soft()).wrap().w_full());
    if mode==Mods {
        let source=&ui.mod_source;
        let busy=disabled || source.reading || ui.presets.len()>=64;
        disabled=busy || source.text.text.trim().is_empty();
        body=body.child(col().key("mod-source-scroll").w_full().h(146.0).radius(7.0).clip_rounded(7.0).fill(bg()).border(1.0,line_strong())
            .scroll(rune::ScrollSpec{stick_bottom:false})
            .child(text_input(&source.text,SMALL.mono()).key("look-source").label("Mod INI sections")
                .placeholder("[RenoDX.DLSS5]\nNRIntensity=0.75",muted()).w_full().min_h(144.0).padding(10.0).wrap()
                .fill(bg()).color(ink()).autofocus().disabled(source.reading)
                .on_edit(|s:&mut UiState|{s.settings.mod_source.error=None;&mut s.settings.mod_source.text})))
            .child(row().w_full().gap(10.0).flex_wrap()
                .child(widgets::button_with_icon("read-mod-files",if source.reading {"Reading..."} else {"Read mod INIs"},Secondary,false,busy,Some(icons::glyph(icons::FOLDEROPEN,16.0,soft()))).on_press(choose_files))
                .child(widgets::button("mods-from-folder","Import from game folder",Ghost,false,busy).on_press(|s:&mut UiState| {
                    s.panel=None;
                    settings_state::import_mod_presets(s,None);
                })));
        if let Some(error)=&source.error {body=body.child(text(error).font(BODY).color(danger()).wrap().w_full());}
    } else if mode==Save {
        disabled|=ui.preset_name.text.trim().is_empty() || ui.preset_name.text.len()>48;
        body=body.child(text_input(&ui.preset_name,BODY).key("dlss5-new-preset").label("Preset name").placeholder("Preset name",muted())
            .w_full().h(38.0).px(10.0).radius(7.0).fill(bg()).border(1.0,line_strong()).color(ink()).autofocus().on_edit(|s:&mut UiState|&mut s.settings.preset_name));
    } else if mode==Code {
        body=body.child(text_input(&ui.preset_import,SMALL.mono()).key("dlss5-import").label("Share code").placeholder("DLSS5-",muted())
            .w_full().h(94.0).padding(10.0).wrap().radius(7.0).fill(bg()).border(1.0,line_strong()).color(ink()).autofocus().on_edit(|s:&mut UiState|&mut s.settings.preset_import));
        if ui.preset_import.text.is_empty() {disabled=true;}
        else {match description(&ui.preset_import.text) {
            Ok(summary)=>body=body.child(notice(summary)),
            Err(error)=>{disabled=true;body=body.child(text(error).font(BODY).color(danger()));}
        }}
    }
    if matches!(mode,Save|Code|Mods) && ui.presets.len()>=64 {
        disabled=true;
        body=body.child(notice("The list holds 64 looks. Delete a preset to make room."));
    }
    let label=match mode {Save=>"Save preset",Code=>"Import and use",Mods=>"Import presets",Delete(_)=>"Delete",Replace(_)=>"Replace look"};
    body.child(row().w_full().gap(9.0).items_center().child(el().grow(1.0))
        .child(widgets::button("look-cancel","Cancel",Secondary,false,false).h(38.0).on_press(|s:&mut UiState|s.panel=None))
        .child(widgets::button("look-confirm",label,if matches!(mode,Delete(_)|Replace(_)) {Danger} else {Primary},false,disabled).h(38.0)
            .on_press(move |s:&mut UiState,tx:&mut Tx| {
                s.panel=None;
                match mode {
                    Replace(None)=>s.panel=Some(Panel::Look(Code)),
                    Replace(Some(index))=>load(s,tx,index),
                    Delete(index)=>if let Some(item)=s.settings.presets.get(index) {
                        if s.fixture_mode {s.settings.presets.remove(index);} else {settings_state::delete_preset(s,item.name.clone());}
                    },
                    Save=>settings_state::save_preset(s),
                    Code=>settings_state::import_preset(s),
                    Mods=>settings_state::import_mod_presets(s,Some(s.settings.mod_source.text.text.clone())),
                }
            })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selected_inis_and_pasted_sections_share_the_same_store() -> Result<(),String> {
        let dir=std::env::temp_dir().join(format!("mfg-selected-ini-{}",std::process::id()));
        std::fs::create_dir(&dir).map_err(|e|e.to_string())?;
        let reshade=dir.join("ReShade.ini");
        let opti=dir.join("OptiScaler.ini");
        let encoded="\u{feff}[RenoDX.DLSS5]\nNRStyle=2\nNRLocalStructure=1.25".encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<_>>();
        std::fs::write(&reshade,encoded).map_err(|e|e.to_string())?;
        std::fs::write(&opti,"[DlssNr]\nEnabled=true\nStyle=1\nWorkingScale=0.75\nPasses=2").map_err(|e|e.to_string())?;
        let source=dlss5::read_mod_files(&[reshade.clone(),opti.clone()])?;
        assert!(source.contains("1.25\n[DlssNr]"));
        assert!(dlss5::read_mod_files(&[dir.join("other.ini")]).is_err());
        assert!(dlss5::import_sections(&dir,"[Unknown]\nStyle=1").is_err());
        assert_eq!(dlss5::import_sections(&dir,&source)?.added.len(),2);
        assert_eq!(dlss5::import_sections(&dir,&source)?.skipped,2);
        assert_eq!(dlss5::presets(&dir)?.len(),2);
        assert!(!dir.join(crate::model::CONTROL_FILE).exists());
        for path in [reshade,opti,dir.join("RTXMFG-Dlss5Presets.txt")] {
            std::fs::remove_file(path).map_err(|e|e.to_string())?;
        }
        std::fs::remove_dir(dir).map_err(|e|e.to_string())
    }
}
