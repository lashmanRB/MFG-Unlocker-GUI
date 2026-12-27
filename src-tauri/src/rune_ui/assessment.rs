use rune::{col,el,row,text,text_input,Align,Color,El,Link,LinkPaint,Span,Tx};
use crate::model::{CompatReport,GameEntry};
use super::desk::{self,Desk,entry,group,result,separator,value};
use super::settings_view::{action,notice};
use super::state::{Panel,UiState};
use super::theme::{bg,danger,ink,line_strong,muted,second,soft,success,warn,BODY};
use super::{format,icons,notes,widgets};
use widgets::ButtonKind::Secondary;

pub(super) fn api(c:&CompatReport) -> &'static str {
    if c.has_dx12 {"DirectX 12"} else if c.has_dx11 {"DirectX 11"} else if c.has_vulkan {"Vulkan"}
    else if c.has_dx9 || c.has_dx10 {"DirectX 9/10"} else {"Unknown"}
}

pub(super) fn assessment(game:&GameEntry) -> (&'static str,&'static str,Color) {
    let c=&game.compat;
    if game.exe_path.is_none() {return ("Check executable","Select the executable or scan its game folder to check local components.",warn());}
    if c.bits==32 {return ("32-bit","The scene feed requires a 64-bit executable.",danger());}
    if c.has_opti_scaler {return ("OptiScaler","OptiScaler is present. Use its supported plugin route instead of adding a second proxy.",warn());}
    match c.state.as_str() {
        "unsupported"=>("Unsupported","This game is not supported. Check the compatibility reports before making changes.",danger()),
        "unsupported-32"=>("32-bit","The scene feed requires a 64-bit executable.",danger()),
        "unsupported-dx9"=>("DX9/10 only","This renderer cannot supply the DirectX 11 or 12 scene feed.",danger()),
        "supported"=>("Hooks found","Frame generation and Streamline components are present. Check the in-game frame generation switch.",success()),
        "likely" if c.has_frame_gen=>("Likely","Frame generation files found without the interposer. Check the installed driver.",second()),
        "likely"=>("Likely","A matching NVIDIA profile may provide the integration through a driver override. Local support is unconfirmed.",second()),
        "scene-feed"|"vulkan-only" if api(c)=="Vulkan"=>("Scene feed","Vulkan supports frame generation with the game's own upscaling. Try winmm.dll or dinput8.dll. Dynamic MFG is unavailable.",second()),
        "scene-feed"=>("Scene feed","The renderer may supply motion and depth without built-in DLSS. Success depends on the game.",second()),
        "no-frame-gen"=>("No FG hooks","Upscaling alone does not provide frame generation.",warn()),
        "scene-candidate"=>("Check renderer","Confirm DirectX 11, DirectX 12 or Vulkan before installing.",warn()),
        _=>("Unknown","Select the executable or scan its game folder to check local components.",muted()),
    }
}

fn overview(s:&UiState,g:&GameEntry,exe:&str) -> El {
    let (label,hint,color)=assessment(g);
    let c=&g.compat;
    let source=g.app_id.map_or_else(||"Manual entry".into(),|id|format!("Steam / App {id}"));
    let size=g.size_on_disk.map_or_else(||"Size unknown".into(),|n|format!("{:.1} GiB",n as f64/1073741824.0));
    let arch=if c.bits==0 {"Architecture unconfirmed".into()} else {format!("{}-bit",c.bits)};
    let profile=if c.nvidia_tier==0 {"No match in snapshot"} else {c.nvidia_name.as_deref().unwrap_or(&g.name)};
    let tier=match c.nvidia_tier {0=>"Not listed".into(),2=>"FG only".into(),n=>format!("{n}x MFG")};
    let age=s.scan.as_ref().and_then(|scan|scan.nvidia_fetched_at).map_or_else(||"Unavailable".into(),format::relative_time);
    let mut list=group(s)
        .child(entry(icons::HARDDRIVE,"Game executable",if g.work_dir==g.install_dir {"Game root"} else {&g.work_dir},value(exe,ink())))
        .child(separator()).child(entry(icons::FOLDEROPEN,&source,&g.install_dir,value(size,ink())))
        .child(separator()).child(entry(desk::MONITOR,"Renderer",&arch,value(api(c),ink())))
        .child(separator()).child(entry(icons::CPU,"NVIDIA profile",profile,value(tier,second())))
        .child(separator()).child(entry(desk::CLOCK,"NVIDIA list","Cached reference, not a live check",value(age,ink())));
    if let Some(info)=s.reports.get(g.app_id) {
        list=list.child(separator()).child(entry(icons::MESSAGESQUARETEXT,"Community notes",info.notes.first().map_or("",|n|n.text.as_str()),
            widgets::button("assessment-notes",notes::verdict_label(&info.verdict),Secondary,false,false).on_press(|s:&mut UiState|s.panel=Some(Panel::Community))));
    }
    let mut body=col().gap(15.0).child(result(label,hint,color)).child(list);
    if s.scene_runtime_recommended(g) {body=body.child(notice("For this RTX system, include the separate Streamline runtime with the mod."));}
    body.child(notice("Assessment based on available evidence. A profile match is not a successful launch."))
}

fn verdict(info:&notes::GameNotes) -> Color {
    match info.verdict.as_str() {"works"=>success(),"broken"=>danger(),_=>warn()}
}

fn entries(info:&notes::GameNotes,prefix:&str) -> El {
    let mut list=col().w_full();
    for (i,note) in info.notes.iter().enumerate() {
        let full=format!("{} View source",note.text);
        let end=full.len();
        let start=end-"View source".len();
        let link=Link::new(start..end,note.source.clone()).href(note.source.clone()).hover(LinkPaint::new().color(ink()).underline(line_strong()));
        if i>0 {list=list.child(separator());}
        list=list.child(text(full).key(format!("{prefix}note-text-{i}")).font(BODY.lh(20.0)).color(soft()).wrap().w_full().py(12.0)
            .spans(vec![Span::new(start,end).color(second()).underline(line_strong())]).link(link)
            .on_link(|_:&mut UiState,url:&str,tx:&mut Tx|{let _=tx.open_url(url);}));
    }
    list
}

fn tracker(s:&UiState) -> El {desk::link("tracker","Compatibility tracker",&s.reports.tracker)}

fn community(s:&UiState,g:&GameEntry) -> El {
    let mut body=col().gap(16.0);
    if let Some(info)=s.reports.get(g.app_id) {
        let context=format!("Curated {}. Reports refer to specific builds and are not a guarantee for this installation.",s.reports.updated);
        body=body.child(result(notes::verdict_label(&info.verdict),&context,verdict(info))).child(group(s).child(entries(info,"")));
    } else {
        body=body.child(result("No community reports","No report matched this Steam app ID. Missing reports do not mean the game is unsupported.",muted()));
    }
    if let Some(error)=&s.reports.error {body=body.child(text(error).font(BODY).color(danger()).wrap().w_full());}
    body.child(row().w_full().gap(8.0).flex_wrap()
        .child(widgets::button("all-reports","All reports",Secondary,false,false).on_press(|s:&mut UiState| {
            s.reports.search.replace_text("");s.reports.expanded.clear();s.panel=Some(Panel::Reports);
        })).child(tracker(s))
        .child(widgets::button_with_icon("load-notes",if s.reports.loading {"Reading..."} else {"Load notes database"},Secondary,false,s.reports.loading,
            Some(icons::glyph(icons::FOLDEROPEN,16.0,soft()))).on_press(notes::choose)))
}

fn catalog(s:&UiState) -> Desk<'static> {
    let search=row().w_full().gap(10.0).items_center()
        .child(text_input(&s.reports.search,BODY).key("report-search").label("Find community reports").placeholder("Find a game, topic or verdict",muted())
            .grow(1.0).shrink().h(36.0).px(10.0).radius(7.0).fill(bg()).border(1.0,line_strong()).color(ink()).align_y(Align::Center).autofocus()
            .on_edit(|s:&mut UiState|&mut s.reports.search)).child(tracker(s));
    let mut list=group(s);
    let rows=s.reports.matches();
    if rows.is_empty() {list=list.child(text("No matching reports.").font(BODY).color(muted()).py(14.0));}
    for (index,(id,info)) in rows.into_iter().enumerate() {
        let expanded=s.reports.expanded.contains(&id);
        if index>0 {list=list.child(separator());}
        let count=info.notes.len();
        let meta=format!("{count} report{}",if count==1 {""} else {"s"});
        let end=row().items_center().gap(7.0).child(value(notes::verdict_label(&info.verdict),verdict(info)))
            .child(icons::glyph(if expanded {"M5 15L12 8L19 15"} else {icons::CHEVRONDOWN},15.0,muted()));
        list=list.child(action(format!("report-{id}"),&info.name).w_full().px(10.0).child(entry(icons::MESSAGESQUARETEXT,&info.name,&meta,end))
            .on_press(move |s:&mut UiState| {if !s.reports.expanded.insert(id) {s.reports.expanded.remove(&id);}}));
        if expanded {list=list.child(super::motion::fade(entries(info,&format!("{id}-")).key(format!("details-{id}")),0.0,0.54,0.0));}
    }
    Desk{title:"Community reports",icon:icons::MESSAGESQUARETEXT,subtitle:format!("{} games / Curated {}",s.reports.games.len(),s.reports.updated),
        origin:"notes",tabs:None,body:col().gap(14.0).child(search).child(list),footer:desk::actions(None,Some(Panel::Community))}
}

pub(super) fn view(s:&UiState,panel:Panel,width:f32,height:f32) -> El {
    if panel==Panel::Reports {return catalog(s).show(s,width,height);}
    let Some(game)=s.selected_game() else {return el()};
    let exe=game.exe_path.as_deref().and_then(|p|p.rsplit(['/', '\\']).next()).unwrap_or("No executable");
    let label=s.reports.get(game.app_id).map_or_else(||"Community".to_owned(),|info|format!("Community ({})",info.notes.len()));
    let mut tabs=row().w_full().items_center().gap(if width<590.0 {12.0} else {27.0});
    for (id,name,icon) in [(Panel::Compatibility,"Assessment",desk::CHECKLIST),(Panel::Components,"Components",icons::LAYERS),(Panel::Community,&label,icons::MESSAGESQUARETEXT)] {
        tabs=tabs.child(desk::tab(id,name,icon,id==panel));
    }
    let body=match panel {
        Panel::Community=>community(s,game),
        Panel::Components=>super::view::components(s,game),
        _=>overview(s,game,exe),
    };
    let choose=widgets::minor("choose-executable","Choose executable",icons::FILE,muted())
        .on_press(|s:&mut UiState|s.panel=Some(Panel::Executable));
    Desk{title:"Compatibility",icon:desk::CHECKLIST,subtitle:format!("{} / {exe}",game.name),origin:"compatibility",tabs:Some(tabs),body,
        footer:desk::actions(Some(choose),None)}.show(s,width,height)
}
