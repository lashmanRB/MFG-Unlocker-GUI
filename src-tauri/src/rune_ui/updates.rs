use rune::{col,el,row,text,El};
use crate::app_core::{self,UpdateTarget};
use crate::appupdate::AppUpdate;
use crate::model::GameEntry;
use super::desk::{self,Desk,entry,group,result,separator,value};
use super::state::{self,Panel,UiState};
use super::theme::{accent_ink,ink,muted,second,soft,success,warn,BODY,TITLE};
use super::{icons,settings_view,widgets};
use widgets::ButtonKind::{Primary,Secondary};

#[derive(Default)]
pub(super) struct Center {
    pub app:Option<AppUpdate>,
    pub app_error:Option<String>,
    pub error:Option<String>,
    pub package_error:Option<String>,
    pub failures:Vec<String>,
}

pub(super) fn activity(s:&UiState) -> Option<String> {
    if s.app_update_installing {return Some("Installing application update".into());}
    if s.settings.saving {return Some("Saving game settings".into());}
    if s.applying_exe {return Some("Checking executable".into());}
    if s.adding {return Some("Adding game".into());}
    if s.sources.merging {return Some("Adding library".into());}
    if s.scanning {return Some(s.scan_progress.as_ref().map_or_else(||"Scanning library".into(),|p|p.stage.clone()));}
    if s.auto_update_busy {
        return Some(match &s.update_progress {
            Some(p) if p.total>0=>format!("{} / {}  -  {}",p.done,p.total,p.stage),
            Some(p)=>p.stage.clone(),
            None=>"Checking mod releases".into(),
        });
    }
    if s.app_check_busy {return Some("Checking application version".into());}
    if s.plan.reading || s.proxy_loading {return Some("Checking game files".into());}
    if s.settings.loading {return Some("Reading game settings".into());}
    if s.settings.presets_busy.is_some() {return Some("Updating presets".into());}
    None
}

pub(super) fn indicator(message:String) -> El {
    use rune::{Beat,Sequence};
    const PULSE:&[Beat]=&[Beat::new(0.0),Beat::new(0.65).opacity(0.32),Beat::new(1.3)];
    row().key("background-activity").role("status").label(message.clone()).items_center().gap(8.0).min_w(0.0).shrink()
        .child(el().size(8.0,8.0).radius(4.0).fill(second()).sequence(Sequence::new(PULSE).repeating()))
        .child(text(&message).font(BODY).color(second()).shrink().truncate().help(message))
}

pub(super) fn restart_block(s:&UiState) -> Option<&'static str> {
    if s.settings.dirty() || s.settings.drafts.has_parked() || s.settings.editor.guide.is_some() {
        Some("Apply or discard your unsaved game settings before restarting.")
    } else if s.auto_update_busy || s.scanning || s.settings.saving || s.settings.presets_busy.is_some() || s.install_busy.is_some() || s.bulk.is_some() || s.adding || s.sources.merging || s.applying_exe {
        Some("Wait for the current operation to finish before restarting.")
    } else {None}
}

pub(super) fn blocker(s:&UiState,g:&GameEntry) -> Option<&'static str> {
    if s.prefs.pinned.contains(&g.id) {return Some("Pinned");}
    if g.exe_path.is_none() {return Some("Choose an executable");}
    if g.compat.has_opti_scaler {return Some("OptiScaler detected");}
    if g.compat.bits==32 || g.compat.state.starts_with("unsupported") {return Some("Unsupported target");}
    let install=g.install.as_ref()?;
    if install.sha256.len()!=64 {return Some("Check proxy ownership");}
    if install.version.as_deref().and_then(crate::appupdate::version_key).is_none() {return Some("Unknown installed version");}
    None
}

pub(super) fn outdated(g:&GameEntry,tag:&str) -> bool {
    g.install.as_ref().is_some_and(|i|i.version.as_deref().is_none_or(|v|app_core::older(v,tag) || v!=tag && crate::appupdate::version_key(v).is_none()))
}

pub(super) fn targets(s:&UiState,reviewed:bool) -> Vec<UpdateTarget> {
    s.games.iter().filter_map(|g| {
        let install=g.install.as_ref()?;
        if blocker(s,g).is_some() || reviewed && !outdated(g,&s.release.as_ref()?.tag) {return None;}
        Some(UpdateTarget{id:g.id.clone(),work:g.work_dir.clone().into(),dll:install.dll_name.clone(),version:install.version.clone()?,sha256:install.sha256.clone()})
    }).collect()
}

fn check(s:&mut UiState) {
    if s.fixture_mode {return;}
    state::start_auto_update(s,true,false);
    state::start_app_update_check(s);
}

fn pending<'a>(s:&'a UiState,tag:&str,review:bool) -> Vec<&'a GameEntry> {
    s.games.iter().filter(|g|outdated(g,tag) && (!review || blocker(s,g).is_none())).collect()
}

fn installations(s:&UiState,items:&[&GameEntry],tag:&str,review:bool) -> El {
    let mut list=group(s);
    for (index,&game) in items.iter().enumerate() {
        let Some(info)=&game.install else {continue};
        let current=info.version.as_deref().unwrap_or("Unknown version");
        let reason=blocker(s,game).map_or_else(||format!("Update to {tag}"),str::to_owned);
        let hint=if review {format!("{current} / {} / {}",info.dll_name,game.work_dir)} else {format!("{current} / {reason}")};
        if index>0 {list=list.child(separator());}
        let id=game.id.clone();
        let pinned=s.prefs.pinned.contains(&id);
        let control=if review {value(tag,second())} else {
            widgets::button(format!("pin-{id}"),if pinned {"Unpin"} else {"Pin"},Secondary,false,s.auto_update_busy)
                .on_press(move |s:&mut UiState| {
                    if !s.prefs.pinned.remove(&id) {s.prefs.pinned.insert(id.clone());}
                    s.persist_preferences();
                })
        };
        list=list.child(entry(icons::HARDDRIVE,&game.name,&hint,control).key(format!("update-{}",game.id)));
    }
    list
}

fn mod_tab(s:&UiState) -> El {
    let tag=s.release.as_ref().map_or("Unavailable",|r|r.tag.as_str());
    let cache=s.release.as_ref().and_then(|r|r.cached_version.as_deref());
    let stale=pending(s,tag,false);
    let ready=pending(s,tag,true).len();
    let pinned=stale.iter().filter(|g|s.prefs.pinned.contains(&g.id)).count();
    let installed=s.games.iter().filter(|g|g.install.is_some()).count();
    let summary=format!("{pinned} pinned / {} require review / {installed} modded game{}.",stale.len()-ready-pinned,if installed==1 {""} else {"s"});
    let heading=if s.auto_update_busy {result(if s.updating_all {"Updating mods"} else {"Checking releases"},&activity(s).unwrap_or_default(),second())}
        else if let Some(error)=&s.updates.package_error {result("Package rejected",error,warn())}
        else if let Some(error)=&s.updates.error {result("Release server offline",error,warn())}
        else if s.release.is_none() {result("Release not checked","Check again to look for a release.",muted())}
        else if stale.is_empty() {result("All installations are current",&summary,success())}
        else {result(&format!("{ready} ready to update"),&summary,second())};
    let current=if s.prefs.automatic {"On"} else {"Off"};
    let auto=settings_view::select_field(s,"automatic-updates","Automatic updates",current,current.into(),&[("On","On"),("Off","Off")],s.auto_update_busy,|s,v| {
        s.prefs.automatic=v=="On";
        s.persist_preferences();
    }).w(192.0);
    let download=cache==Some(tag) && s.updates.package_error.is_none();
    let info=group(s).child(entry(icons::LAYERS,"Mod release",if s.updates.error.is_some() {"Last known release"} else {"MFG Unlocker"},value(tag,ink())))
        .child(separator()).child(entry(icons::DOWNLOAD,"Cached package","Offline installation cache",value(cache.unwrap_or("No cache"),if download {success()} else {warn()})))
        .child(separator()).child(entry(icons::REFRESHCW,"Automatic updates","Update eligible games when refreshing the library.",auto));
    let mut body=col().key("mod-release-details").gap(15.0).child(heading).child(info)
        .child(row().w_full().gap(8.0).flex_wrap()
            .child(widgets::button_with_icon("update-all",format!("Update all ({ready})"),Primary,false,ready==0 || !download || s.auto_update_busy || s.scanning || s.install_busy.is_some(),Some(icons::glyph(icons::DOWNLOAD,16.0,accent_ink())))
                .px(15.0).h(38.0).on_press(|s:&mut UiState|s.panel=Some(Panel::ReviewUpdates)))
            .child(desk::link("mod-releases","Releases","https://github.com/dashdogy/MFG-Unlocker/releases"))
            .child(desk::link("mod-source","Source","https://github.com/dashdogy/MFG-Unlocker")));
    for error in &s.updates.failures {body=body.child(settings_view::notice(error));}
    if !stale.is_empty() {body=body.child(text("Older installations").font(TITLE).color(ink())).child(installations(s,&stale,tag,false));}
    body
}

fn application(s:&UiState) -> El {
    let current=concat!("v",env!("CARGO_PKG_VERSION"));
    let offer=s.updates.app.as_ref();
    let available=offer.is_some_and(|u|u.available);
    let heading=if s.app_check_busy {result("Checking application version","Looking for the latest Windows release.",second())}
        else if let Some(error)=&s.updates.app_error {result("Cannot check application version",error,warn())}
        else if available {result("Application update available","Compare versions and review the release notes before restarting.",second())}
        else {result(&format!("MFG Unlocker GUI {current}"),"Application updates keep installed games and saved profiles separate.",if offer.is_some() {success()} else {muted()})};
    let info=group(s).child(entry(desk::MONITOR,"Installed version","Application, not the mod",value(current,ink())))
        .child(separator()).child(entry(icons::DOWNLOAD,"Available version",if s.updates.app_error.is_some() {"Last known release"} else {"Windows application"},value(offer.map_or("Not checked",|u|u.tag.as_str()),second())));
    let mut tools=row().w_full().items_center().gap(8.0);
    if available {
        tools=tools.child(widgets::button("review-app","Review update",Primary,false,s.app_check_busy).h(38.0).px(16.0).on_press(|s:&mut UiState| {
            s.app_update=s.updates.app.clone();s.app_update_error=None;
        }));
    }
    tools=tools.child(desk::link("app-releases","Releases","https://github.com/lashmanRB/MFG-Unlocker-GUI/releases"));
    col().key("application-release-details").gap(15.0).child(heading).child(info).child(tools)
}

pub(super) fn view(s:&UiState,panel:Panel,width:f32,height:f32) -> El {
    if panel==Panel::ReviewUpdates {
        let tag=s.release.as_ref().map_or("Unavailable",|r|r.tag.as_str());
        let items=pending(s,tag,true);
        let body=col().gap(14.0).child(settings_view::notice("Close these games before updating. Each installation keeps its existing proxy name and folder."))
            .child(installations(s,&items,tag,true));
        let footer=row().w_full().items_center().gap(9.0).child(el().grow(1.0))
            .child(widgets::button("cancel-updates","Cancel",Secondary,false,false).h(38.0).on_press(|s:&mut UiState|s.panel=Some(Panel::Updates)))
            .child(widgets::button("confirm-updates",format!("Update {}",items.len()),Primary,false,items.is_empty() || s.auto_update_busy || s.scanning).h(38.0)
                .on_press(super::bulk_state::update_reviewed));
        return Desk{title:"Update all",subtitle:format!("{} ready / {tag}",items.len()),icon:icons::DOWNLOAD,origin:"updates",tabs:None,body,footer}.show(s,width,height);
    }
    let app=panel==Panel::Application;
    let tabs=row().w_full().gap(27.0).items_center().child(desk::tab(Panel::Updates,"Mod",icons::LAYERS,!app))
        .child(desk::tab(Panel::Application,"Application",desk::MONITOR,app));
    let busy=s.auto_update_busy || s.app_check_busy;
    let retry=widgets::minor("check-again",if busy {"Checking..."} else if s.updates.package_error.is_some() {"Retry download"} else {"Check again"},icons::SYNC,soft())
        .disabled(busy).on_press(check);
    Desk{title:"Updates",icon:icons::DOWNLOAD,origin:"updates",subtitle:"Check mod and application releases separately from installation.".into(),tabs:Some(tabs),
        body:if app {application(s)} else {mod_tab(s)},footer:desk::actions(Some(retry),None)}.show(s,width,height)
}

pub(super) fn offer(s:&UiState,update:&AppUpdate,width:f32,height:f32) -> El {
    let blocked=restart_block(s);
    let busy=s.app_update_installing;
    let mut body=col().key("offer-details").gap(15.0).child(text("Application versions").font(TITLE).color(ink()))
        .child(group(s).child(entry(desk::MONITOR,"Installed","",value(&update.current,ink()))).child(separator())
            .child(entry(icons::DOWNLOAD,"Available",&update.asset_name,value(&update.latest,second()))));
    let notes=update.notes.lines().map(str::trim).filter(|line|!line.starts_with(['#','<'])).collect::<Vec<_>>().join("\n");
    if !notes.trim().is_empty() {body=body.child(text("Release notes").font(TITLE).color(ink()))
        .child(text(notes.trim()).key("app-update-notes").font(BODY.lh(20.0)).color(soft()).wrap().w_full().selectable(true));}
    if let Some(error)=&s.app_update_error {body=body.child(result("Update failed",error,warn()));}
    body=body.child(settings_view::notice(blocked.unwrap_or("The app will close and restart. Your saved settings and installed mods stay in place.")));
    let footer=row().w_full().gap(9.0).items_center().child(el().grow(1.0))
        .child(widgets::button("app-update-later","Later",Secondary,false,busy).h(38.0).px(16.0).on_press(state::dismiss_app_update))
        .child(widgets::button("app-update-install",if busy {"Updating..."} else {"Update and restart"},Primary,false,busy || blocked.is_some()).h(38.0).px(16.0).on_press(state::install_app_update));
    Desk{title:"Update application",subtitle:"MFG Unlocker GUI for Windows".into(),icon:icons::DOWNLOAD,origin:"updates",tabs:None,body,footer}.show(s,width,height)
}
