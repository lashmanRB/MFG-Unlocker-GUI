use rune::{col,el,row,text,El,FileDialogOptions,Tx};
use crate::model::{normalize_path,GameEntry,GpuInfo,ScanResult,SteamLibrary,SteamScan};
use crate::steam::{self,source::Review};
use super::desk::{self,Desk,entry,group,result,separator,value};
use super::state::{self,Panel,RailFilter,ToastTone,UiState,WorkspaceTab};
use super::theme::{ink,muted,soft,success,warn,TITLE};
use super::{icons,settings_view,widgets};
use widgets::ButtonKind::{Primary,Secondary};

#[derive(Default)]
pub(super) struct Sources {
    pub review:Option<Review>,
    pub error:Option<String>,
    pub merging:bool,
    reading:bool,
    ticket:u64,
}

pub(super) fn open(s:&mut UiState) {
    if s.sources.merging {return;}
    s.sources=Sources{ticket:s.sources.ticket.wrapping_add(1),..Default::default()};
    s.panel=Some(Panel::Discovery);
}

fn choose(s:&mut UiState,tx:&mut Tx) {
    if s.fixture_mode || s.sources.reading {return;}
    s.sources.error=None;
    let ticket=s.sources.ticket;
    let options=FileDialogOptions{title:"Choose steamapps or its parent library".into(),add_to_recent:false,..FileDialogOptions::default()};
    tx.open_folder(options,move |s:&mut UiState,answer,_| {
        if s.panel!=Some(Panel::Discovery) || s.sources.ticket!=ticket {return;}
        let path=match answer {
            Ok(Some(path))=>path, Ok(None)=>return, Err(e)=>{s.sources.error=Some(e.to_string());return;}
        };
        let Some(handle)=s.handle.clone() else {return};
        s.sources.reading=true;
        let task=rune::task::spawn("Read Steam manifests",move || {
            let review=steam::source::review(&path);
            handle.update_if(move |s:&mut UiState,_:&mut Tx| {
                if s.panel!=Some(Panel::Discovery) || s.sources.ticket!=ticket {return false;}
                s.sources.reading=false;
                match review {
                    Ok(review)=>{s.sources.review=Some(review);s.panel=Some(Panel::ReviewLibrary);}
                    Err(error)=>s.sources.error=Some(error),
                }
                true
            });
        });
        if let Err(e)=task {s.sources.reading=false;s.sources.error=Some(e.to_string());}
    });
}

pub(super) fn clear_filters(s:&mut UiState) {
    s.search.replace_text("");
    s.last_search.clear();
    s.filter=RailFilter::All;
    s.compatibility=RailFilter::All;
    s.clear_selection();
}

fn merged(s:&mut UiState,entries:Vec<GameEntry>,root:String,tx:&mut Tx) {
    let mut scan=s.scan.clone().unwrap_or_else(||ScanResult {
        scan:SteamScan{steam_path:None,libraries:Vec::new(),games:Vec::new(),errors:Vec::new()},
        manual:Vec::new(),gpu:GpuInfo{name:"Unknown GPU".into(),family:"unknown".into(),driver:None,max_multiplier:0},nvidia_fetched_at:None,
    });
    if !scan.scan.libraries.iter().any(|lib|normalize_path(&lib.path)==normalize_path(&root)) {
        scan.scan.libraries.push(SteamLibrary{label:steam::library_label(std::path::Path::new(&root)),path:root});
    }
    let ids:std::collections::HashSet<_>=entries.iter().map(|g|g.id.as_str()).collect();
    let existing=s.games.iter().filter(|g|ids.contains(g.id.as_str())).count();
    let added=entries.len().saturating_sub(existing);
    scan.manual.retain(|g|!ids.contains(g.id.as_str()));
    scan.scan.games.retain(|g|!ids.contains(g.id.as_str()));
    scan.scan.games.extend(entries);
    s.sources.review=None;
    s.panel=None;
    clear_filters(s);
    s.apply_refresh(scan);
    s.push_toast(tx,ToastTone::Ok,format!("{added} new games / {existing} existing entries"));
}

fn merge(s:&mut UiState) {
    if s.sources.merging || s.scanning || s.fixture_mode {return;}
    let (Some(review),Some(handle))=(s.sources.review.clone(),s.handle.clone()) else {return};
    s.sources.merging=true;
    s.sources.error=None;
    let root=review.root.to_string_lossy().into_owned();
    let task=rune::task::spawn("Merge Steam library",move || {
        let result=crate::app_core::sources::merge(review);
        handle.update(move |s:&mut UiState,tx:&mut Tx| {
            s.sources.merging=false;
            match result {
                Ok(entries)=>merged(s,entries,root,tx),
                Err(error)=>{s.sources.error=Some(error);s.panel=Some(Panel::Discovery);}
            }
        });
    });
    if let Err(e)=task {s.sources.merging=false;s.sources.error=Some(e.to_string());}
}

fn refresh(s:&mut UiState) {
    if s.fixture_mode || s.scanning || s.sources.merging {return;}
    s.panel=None;
    s.sources.error=None;
    state::request_refresh(s);
}

pub(super) fn refreshed(s:&mut UiState,tx:&mut Tx) {
    if s.panel!=Some(Panel::Refreshing) {return;}
    clear_filters(s);
    s.tab=WorkspaceTab::Overview;
    if s.scan.as_ref().is_some_and(|r|!r.scan.errors.is_empty()) {s.panel=Some(Panel::ScanResults);}
    else {
        s.panel=None;
        s.push_toast(tx,ToastTone::Ok,format!("{} games detected / Refresh complete",s.games.len()));
    }
}

pub(super) fn failed(s:&mut UiState,error:String,tx:&mut Tx) {
    if s.scan.is_none() {s.phase=state::LoadPhase::Error(error.clone());}
    if s.panel==Some(Panel::Refreshing) {
        s.sources.error=Some(error);
        s.panel=Some(Panel::ScanResults);
    } else {s.push_toast(tx,ToastTone::Error,format!("Scan failed: {error}"));}
}

fn actions(key:&str,label:&str,cancel:&str,busy:bool,run:fn(&mut UiState)) -> El {
    row().w_full().items_center().gap(9.0).child(el().grow(1.0))
        .child(widgets::button("source-cancel",cancel,Secondary,false,false).px(16.0).h(38.0).on_press(desk::close))
        .child(widgets::button(key,label,Primary,false,busy).px(16.0).h(38.0).on_press(run))
}

fn sources(s:&UiState) -> Desk<'static> {
    let manual=s.games.iter().filter(|g|g.source=="manual").count();
    let libraries=s.scan.as_ref().map_or(&[][..],|scan|scan.scan.libraries.as_slice());
    let paths=libraries.iter().map(|lib|lib.path.as_str()).collect::<Vec<_>>().join("\n");
    let behavior=if s.prefs.automatic {"Eligible mods update automatically."} else {"Automatic mod updates are off."};
    let hint=format!("{manual} manually added. Refresh checks artwork, NVIDIA profiles and releases. {behavior}");
    let busy=s.scanning || s.adding || s.sources.reading || s.settings.saving;
    let browse=widgets::button_with_icon("choose-steamapps",if s.sources.reading {"Reading..."} else {"Choose steamapps"},Secondary,false,busy,Some(icons::glyph(icons::FOLDEROPEN,17.0,soft()))).h(34.0).on_press(choose);
    let add=widgets::button_with_icon("source-add","Add game",Secondary,false,busy,Some(icons::glyph(icons::PLUS,16.0,soft()))).h(34.0)
        .on_press(|s:&mut UiState,tx:&mut Tx|{s.panel=None;super::view::choose_add_game(s,tx);});
    let list=group(s).child(entry(icons::LAYERS,"Steam libraries",if paths.is_empty() {"No libraries detected"} else {&paths},browse))
        .child(separator()).child(entry(icons::FOLDEROPEN,"Manual folders","Select a game folder to inspect local filenames and sizes.",add));
    let mut body=col().gap(14.0).child(result(&format!("{} games in this library",s.games.len()),&hint,if s.games.is_empty() {muted()} else {success()}))
        .child(text("Sources").font(TITLE).color(ink())).child(list);
    if let Some(error)=&s.sources.error {body=body.child(result("Cannot read library",error,warn()));}
    if let Some(scan)=&s.scan {
        for error in &scan.scan.errors {body=body.child(settings_view::notice(error));}
    }
    body=body.child(settings_view::notice("Choose steamapps to review installed game manifests before merging. Existing installation records are kept."));
    Desk{title:"Steam discovery",icon:icons::REFRESHCW,subtitle:"Steam libraries and manual game folders".into(),origin:"refresh",tabs:None,body,
        footer:actions("refresh-all","Refresh all","Cancel",busy,refresh)}
}

fn review(s:&UiState,review:&Review) -> Desk<'static> {
    let mut list=group(s);
    for (index,game) in review.apps.iter().enumerate() {
        if index>0 {list=list.child(separator());}
        let folder=game.install_dir.file_name().unwrap_or_default().to_string_lossy();
        list=list.child(entry(icons::HARDDRIVE,&game.name,&folder,value(format!("App {}",game.app_id),ink())));
    }
    let mut body=col().gap(14.0).child(settings_view::notice("Existing installations are kept. New game folders will be checked for executables and graphics components."))
        .child(text(review.root.display().to_string()).font(super::theme::BODY).color(soft()).wrap().w_full()).child(list);
    if let Some(error)=&s.sources.error {body=body.child(result("Could not merge library",error,warn()));}
    let busy=s.sources.merging;
    Desk{title:"Review Steam library",icon:icons::LAYERS,subtitle:format!("{} manifests / {} skipped",review.apps.len(),review.skipped),origin:"refresh",tabs:None,body,
        footer:actions("merge-library",if busy {"Merging..."} else {"Merge library"},"Cancel",busy || s.scanning,merge)}
}

pub(super) fn view(s:&UiState,panel:Panel,width:f32,height:f32) -> El {
    let desk=match panel {
        Panel::ReviewLibrary=>s.sources.review.as_ref().map_or_else(||sources(s),|r|review(s,r)),
        Panel::Refreshing=>{
            let progress=s.scan_progress.as_ref();
            let stage=progress.map_or("Checking the saved library",|p|p.stage.as_str());
            let count=progress.filter(|p|p.total>0).map_or_else(String::new,|p|format!("{} / {}",p.done,p.total));
            let body=col().gap(15.0).child(result(stage,&count,soft()))
                .child(super::view::progress_bar("refresh-progress",(width-96.0).min(704.0),progress.map_or(0.0,|p|p.fraction())));
            Desk{title:"Refreshing library",icon:icons::REFRESHCW,subtitle:"Steam and manual folders".into(),origin:"refresh",tabs:None,body,
                footer:row().w_full().items_center().justify_end().child(widgets::button("hide-scan","Run in background",Secondary,false,false).h(38.0).on_press(desk::close))}
        }
        Panel::ScanResults=>{
            let failure=s.sources.error.is_some();
            let mut body=col().gap(12.0);
            if let Some(error)=&s.sources.error {
                body=body.child(result("Cannot read Steam libraries",error,warn())).child(settings_view::notice("Check the drive and permissions. Your last good library and installation records are unchanged."));
            } else if let Some(scan)=&s.scan {
                for message in &scan.scan.errors {body=body.child(settings_view::notice(message));}
            }
            Desk{title:if failure {"Library unavailable"} else {"Scan results"},icon:icons::TRIANGLEALERT,subtitle:format!("{} games shown",s.games.len()),origin:"refresh",tabs:None,body,
                footer:if failure {actions("retry-library","Retry","Keep library",s.scanning,refresh)} else {desk::actions(None,None)}}
        }
        _=>sources(s),
    };
    desk.show(s,width,height)
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::{fixtures,view};
    use rune::{Runtime,Env};

    #[test]
    fn merge_updates_one_row_per_folder_and_keeps_drafts() {
        let mut initial=UiState::new(None);
        fixtures::scene_filtered(&mut initial);
        initial.settings.form.as_mut().unwrap().multiplier=6;
        let before=initial.settings.form.clone();
        let id=initial.selected_id.clone();
        let mut rt=Runtime::new(initial,view::view,(1200.0,780.0),Env::new(true,1.0)).strict_keys(true);
        rt.frame(0.0);
        for _ in 0..2 {
            rt.update(|s,tx| {
                let mut other=s.games[0].clone();
                other.id="game:f:\\another".into();
                other.install_dir="F:\\Another".into();
                other.install=None;
                merged(s,vec![s.games[0].clone(),other],"F:\\Extra".into(),tx);
            });
            rt.frame(0.0);
            assert_eq!(rt.state.games.len(),5);
            assert_eq!(rt.state.scan.as_ref().unwrap().scan.libraries.len(),2);
            assert_eq!(rt.state.selected_id,id);
            assert_eq!(rt.state.settings.form,before);
        }
    }
}
