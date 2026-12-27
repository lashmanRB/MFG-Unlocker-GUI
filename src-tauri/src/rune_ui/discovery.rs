use rune::{col,el,row,text,text_input,Align,El,FileDialogOptions,PopupMenu,TextEdit,Tx};
use crate::app_core::manual;
use super::picker::Trigger;
use crate::model::normalize_path;
use super::{desk,icons,settings_view,widgets};
use super::state::{Panel,UiState};
use super::theme::{bg,danger,ink,line_strong,muted,soft,BODY,BODY_MED};
use widgets::ButtonKind::{Primary,Secondary};

#[derive(Default)]
pub(super) struct Discovery {
    pub name:TextEdit,
    pub exe:TextEdit,
    pub folder:Option<manual::Folder>,
    pub error:Option<String>,
    ticket:u64,
    reading:bool,
}

pub(super) fn open(s:&mut UiState) {
    s.discovery=Discovery{ticket:s.discovery.ticket.wrapping_add(1),..Default::default()};
    s.panel=Some(Panel::AddGame);
}

fn choose(s:&mut UiState,tx:&mut Tx) {
    if s.fixture_mode {return;}
    let ticket=s.discovery.ticket;
    tx.open_folder(FileDialogOptions{title:"Choose game folder".into(),add_to_recent:false,..FileDialogOptions::default()},move |s:&mut UiState,result,_| {
        if s.discovery.ticket!=ticket || s.panel!=Some(Panel::AddGame) {return;}
        let path=match result {
            Ok(Some(path))=>path,Ok(None)=>return,Err(e)=>{s.discovery.error=Some(e.to_string());return;}
        };
        let Some(handle)=s.handle.clone() else {return};
        s.discovery.reading=true;
        s.discovery.error=None;
        let task=rune::task::spawn("Inspect game folder",move || {
            let result=manual::inspect(path);
            handle.update_if(move |s:&mut UiState,_:&mut Tx| {
                if s.discovery.ticket!=ticket || s.panel!=Some(Panel::AddGame) {return false;}
                let d=&mut s.discovery;
                d.reading=false;
                match result {
                    Ok(folder)=>{
                        d.name.replace_text(folder.name.clone());
                        d.exe.replace_text(folder.selected.clone());
                        d.folder=Some(folder);
                    }
                    Err(error)=>{d.error=Some(error);d.folder=None;}
                }
                true
            });
        });
        if let Err(e)=task {s.discovery.error=Some(e.to_string());s.discovery.reading=false;}
    });
}

fn problem(s:&UiState,folder:&manual::Folder) -> Option<&'static str> {
    let d=&s.discovery;
    let root=normalize_path(&folder.root.to_string_lossy());
    if s.games.iter().any(|g|normalize_path(&g.install_dir)==root) {return Some("This folder is already in the library.");}
    if d.name.text.trim().is_empty() || d.name.text.chars().count()>100 || d.name.text.chars().any(char::is_control) {return Some("Enter a game name of up to 100 characters.");}
    if !folder.programs.iter().any(|p|manual::playable(p)) {return Some("No playable program found. Choose another game folder.");}
    let exe=d.exe.text.trim();
    if !folder.programs.iter().any(|p|normalize_path(p)==normalize_path(exe)) {return Some("Choose a program found in this folder.");}
    if !manual::playable(exe) {return Some("Choose the actual game program rather than the launcher or a support tool.");}
    None
}

fn submit(s:&mut UiState) {
    let Some(folder)=&s.discovery.folder else {return};
    if s.fixture_mode || s.adding || s.discovery.reading || problem(s,folder).is_some() {return;}
    s.start_add_manual_game(folder.root.clone(),s.discovery.name.text.trim().to_owned(),s.discovery.exe.text.trim().to_owned());
}

pub(super) fn add_panel(s:&UiState,width:f32,height:f32) -> El {
    let d=&s.discovery;
    let busy=d.reading || s.adding;
    let mut body=col().gap(13.0)
        .child(text("Choose the game root to list executables and component names locally. No files are uploaded or changed.").font(BODY.lh(20.0)).color(soft()).wrap().w_full())
        .child(row().w_full().items_center().gap(12.0)
            .child(widgets::button_with_icon("manual-browse",if d.reading {"Reading..."} else if d.folder.is_some() {"Change folder"} else {"Choose game folder"},Secondary,false,busy,Some(icons::glyph(icons::FOLDEROPEN,17.0,soft()))).h(38.0).on_press(choose))
            .child(text(d.folder.as_ref().map_or_else(String::new,|f|f.root.display().to_string())).font(BODY).color(muted()).wrap().shrink()));
    for (name,label,key,placeholder) in [(true,"Game name","new-game","Name in the library"),(false,"Executable name","new-exe","bin\\Game.exe")] {
        let field=text_input(if name {&d.name} else {&d.exe},BODY).key(key).label(label).placeholder(placeholder,muted()).align_y(Align::Center)
            .w_full().h(38.0).px(11.0).radius(8.0).fill(bg()).border(1.0,line_strong()).color(ink()).disabled(busy)
            .on_edit(move |s:&mut UiState|if name {&mut s.discovery.name} else {&mut s.discovery.exe});
        body=body.child(col().w_full().gap(6.0).child(text(label).font(BODY_MED).color(ink())).child(field));
    }
    let mut disabled=busy || d.folder.is_none();
    if let Some(folder)=&d.folder {
        if !folder.programs.is_empty() {
            body=body.child(settings_view::action("manual-programs","Programs in this folder").role("combobox").w_full().h(37.0).px(10.0).border(1.0,line_strong()).disabled(busy)
                .child(text("Programs in this folder").font(BODY_MED).color(soft()).grow(1.0))
                .child(icons::glyph(icons::CHEVRONDOWN,15.0,muted()))
                .picker(|s:&mut UiState,tx:&mut Tx| {
                    let Some(folder)=&s.discovery.folder else {return};
                    let menu=PopupMenu::picker(folder.programs.iter().map(|p|(p.as_str(),p.as_str())),&s.discovery.exe.text);
                    super::picker::Picker::new(menu,"manual-programs",|s:&mut UiState,pick:Option<&str>,_|if let Some(path)=pick {s.discovery.exe.replace_text(path);}).show(s,tx);
                }));
        }
        if let Some(error)=problem(s,folder) {disabled=true;body=body.child(text(error).font(BODY).color(danger()).wrap().w_full());}
    }
    if let Some(error)=&d.error {body=body.child(text(error).font(BODY).color(danger()).wrap().w_full());}
    let footer=row().w_full().items_center().gap(9.0).child(el().grow(1.0))
        .child(widgets::button("manual-cancel","Cancel",Secondary,false,s.adding).h(38.0).px(16.0).on_press(desk::close))
        .child(widgets::button("manual-add",if s.adding {"Adding..."} else {"Add game"},Primary,false,disabled).h(38.0).px(16.0).on_press(submit));
    desk::Desk{title:"Add a game",subtitle:"Manual folder".into(),origin:"add-game",icon:icons::PLUS,tabs:None,body,footer}.show(s,width.min(588.0),height)
}
