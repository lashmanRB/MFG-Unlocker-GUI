use rune::{canvas, col, el, hairline, row, text, text_input, Align, Color, El, ScrollSpec, Shape, Tx};
use rune::tok::TextStyle;
use crate::model::{GameEntry, StatusSummary};
use super::diagnostics_state::{self,Page};
use super::desk::{self,group,result,separator,value};
use super::format::{format_bytes,relative_time};
use super::sessions::Run;
use super::state::{Panel,UiState,WorkspaceTab};
use super::{dashboard,icons,session_view,settings_view,widgets};
use super::theme::*;
use widgets::ButtonKind::{Ghost,Primary,Secondary};

type Fact<'a> = (&'a str,String,Color);

fn facts(s:&UiState, list:Vec<Fact<'_>>, two:bool) -> El {
    let mut card=group(s);
    for (index,chunk) in list.chunks(if two {2} else {1}).enumerate() {
        if index>0 {card=card.child(separator());}
        let mut line=row().w_full().items_center().gap(24.0);
        for (label,reading,color) in chunk {
            let shown=if reading.trim().is_empty() {"Unknown"} else {reading.as_str()};
            line=line.child(row().w(0.0).grow(1.0).min_w(0.0).items_center().min_h(42.0).gap(8.0).py(7.0)
                .child(icons::glyph(icons::INFO,15.0,muted())).child(text(*label).font(BODY_MED).color(soft()))
                .child(el().grow(1.0)).child(value(shown,*color)));
        }
        card=card.child(line);
    }
    card
}

fn caution(message:&str) -> El {
    row().w_full().items_start().gap(9.0).child(icons::glyph(icons::TRIANGLEALERT,16.0,warn()))
        .child(text(message).font(BODY.lh(19.0)).color(warn()).wrap().grow(1.0).shrink())
}

fn trend(s:&UiState,width:f32) -> El {
    let points=&s.diag.trend;
    let limit=points.iter().map(|p|p.1.max(p.2)).fold(1.0,f32::max)*1.14;
    let mut chart=Shape::new().view_box(width,90.0);
    for displayed in [false,true] {
        let mut path:Vec<_>=points.iter().enumerate().map(|(index,p)| {
            let fps=if displayed {p.2} else {p.1};
            [width*index as f32/(points.len()-1).max(1) as f32,85.0-fps*80.0/limit]
        }).collect();
        if path.len()==1 {path.push([width,path[0][1]]);}
        chart=chart.stroke(path,2.0,if displayed {accent()} else {second()});
    }
    el().key("live-trend").role("img").label("Recent real and DLSS frame rates").w_full().h(90.0)
        .radius(8.0).clip_rounded(8.0).fill(bg()).child(canvas(chart).size(width,90.0))
}

fn multiplier(n:u32) -> String {if n==0 {"Unknown".into()} else {format!("{n}x")}}

fn runtime(s:&UiState,status:&StatusSummary,two:bool) -> El {
    let flag=|key:&str,on:bool| if !status.has(key) {"Unknown"} else if on {"On"} else {"Off"};
    let api=match status.graphics_api {1=>"DirectX 12",2=>"Vulkan",_=>&status.discovery_api};
    let gpu=match status.gpu_family {1=>"Ada",2=>"Ampere",3=>"Conflict",4=>"Turing",5=>"Blackwell",_=>"Unknown"};
    let tier=match status.nvidia_tier {2=>"FG only",4=>"4x MFG",6=>"6x MFG",_=>"Unknown"};
    let owner=match status.dlss5_other_mod {
        0 if !status.has("dlss5OtherMod")=>"Unknown".into(),0=>"None".into(),1=>"RenoDX DLSS".into(),
        2=>"RenoDX DLSS5".into(),3=>"OptiScaler NR".into(),4=>"Another NGX caller".into(),n=>format!("Code {n}"),
    };
    let result=if !status.has("setOptionsResult") && !status.has("lastSetOptionsResult") {"Unknown".into()}
        else if status.last_set_options_result==0 {"Accepted".into()} else {format!("Code {}",status.last_set_options_result)};
    let highlight=|problem|if problem {warn()} else {ink()};
    let list=vec![
        ("Hook bridge",flag("bridgeReady",status.bridge_ready).into(),highlight(status.has("bridgeReady") && !status.bridge_ready)),
        ("Game frame gen",flag("gameFrameGenerationOn",status.game_frame_generation_on).into(),ink()),
        ("Mod applied",flag("appliedFrameGenerationOn",status.applied_frame_generation_on).into(),highlight(status.game_frame_generation_on && !status.applied_frame_generation_on)),
        ("Protocol",if status.protocol_version>0 {status.protocol_version.to_string()} else {String::new()},ink()),
        ("Graphics API",api.into(),ink()),("GPU family",gpu.into(),highlight(status.gpu_family==3)),
        ("NVIDIA tier",tier.into(),ink()),("setOptions",result,highlight(status.last_set_options_result!=0)),
        ("Game engine",status.discovery_engine_name.clone(),ink()),("Renderer",status.discovery_api.clone(),ink()),
        ("Scene feed",status.discovery_feed.clone(),ink()),("DLSS 5 owner",owner,highlight(status.dlss5_other_mod>0)),
        ("XeMFG",if status.xess_active {multiplier(status.xess_applied)} else {flag("xessEnabled",false).into()},ink()),
        ("XeMFG status",if status.xess_active {status.xess_status.clone()} else {"Inactive".into()},ink()),
    ];
    let mut body=col().w_full().gap(12.0).child(text("Runtime inspection").font(TITLE).color(ink())).child(facts(s,list,two));
    if status.dlss5_other_mod>0 {body=body.child(caution("Another mod owns DLSS 5. Check its settings before changing this profile."));}
    body
}

fn latency(s:&UiState,status:&StatusSummary,two:bool) -> El {
    if !status.latency_available {return caution("Latency data is unavailable for this run. Missing measurements are not zero.");}
    let (label,hint)=match status.latency_state {
        2 if !status.live()=>("Last measurements","The heartbeat has stopped or is stale. These timings are from the last snapshot."),
        _ if !status.has("latencyState")=>("Unknown state","No timing details reported."),
        0=>("Monitor off","Enable Latency monitor in the game profile."),
        1=>("Measuring","Waiting for enough frame timing samples."),
        2=>("Live measurements","Times are in milliseconds. P99 shows the slowest one percent threshold."),
        3=>("No markers","No frame markers have arrived."),
        4=>("No outputs","No active display outputs were reported."),
        5=>("No flip times","The driver did not provide presentation times."),
        _=>("Unknown state","No timing details reported."),
    };
    let rows=[("Mean","latencyMeanUs",status.latency_mean_us),("P99","latencyP99Us",status.latency_p99_us),
        ("Real","latencyRealUs",status.latency_real_us),("Game","latencyGameUs",status.latency_game_us),
        ("Frame generation","latencyFgUs",status.latency_fg_us),("Display","latencyDisplayUs",status.latency_display_us)]
        .into_iter().map(|(title,key,us)| {
            if status.latency_state==2 && status.has(key) {(title,format!("{:.1} ms",us as f64/1000.0),ink())}
            else {(title,"Not measured".into(),muted())}
        }).collect();
    let age=if status.has("latencyAgeMs") {format!("{} ms",status.latency_age_ms)} else {"Unknown".into()};
    col().w_full().gap(13.0).child(result(label,hint,if status.latency_state==2 && status.live() {success()} else {second()}))
        .child(facts(s,rows,two)).child(settings_view::notice(format!("Snapshot age: {age}. The probe reads once per launch.")))
}

fn telemetry(s:&UiState,width:f32) -> El {
    let mut tools=row().w_full().items_center().gap(9.0)
        .child(widgets::button_with_icon("read-status","Open status file",Secondary,false,false,Some(icons::glyph(icons::FOLDER,16.0,soft())))
            .h(36.0).on_press(diagnostics_state::choose_status));
    if s.diag.external.is_some() {tools=tools.child(widgets::button("disconnect","Disconnect",Ghost,false,false).on_press(diagnostics_state::disconnect));}
    let mut body=col().w_full().gap(14.0).child(tools);
    if let Some(error)=&s.diag.status_error {return body.child(result("Cannot read status",error,warn()));}
    let Some(status)=s.diag.status.as_ref().filter(|v|v.heartbeat>0) else {
        if s.diag.status_loading {return body.child(settings_view::notice("Reading status..."));}
        return body.child(result("No heartbeat connected","Choose RTXMFG-Universal.status.json in the mod data folder or launch the game with the mod installed. No status is inferred from old sessions.",second()))
            .child(settings_view::notice("The monitor reads the status file every 2 seconds. Nothing is uploaded."));
    };
    let two=width>=590.0;
    let (label,color)=if status.live() {("Live",success())} else if status.age_seconds < if status.protocol_version>=41 {90} else {30} {("Stale",warn())} else {("Not running",warn())};
    let source=s.diag.external.as_ref().and_then(|p|p.file_name()).and_then(|p|p.to_str()).unwrap_or(if s.fixture_mode {"Example status"} else {"Game folder"});
    let pid=if status.pid>0 {status.pid.to_string()} else {"unknown".into()};
    let description=format!("{source} / Every 2 s / {}s old / PID {pid}",status.age_seconds);
    body=body.child(row().w_full().items_center().gap(8.0).child(icons::glyph(icons::ACTIVITY,17.0,color))
        .child(text(label).font(BODY_MED).color(color)).child(el().grow(1.0))
        .child(text(&description).font(BODY).color(muted()).shrink().truncate().help(description.clone())));
    match s.diag.page {
        Page::Runtime=>return body.child(runtime(s,status,two)),
        Page::Latency=>return body.child(latency(s,status,two)),
        _=>(),
    }
    if status.live() && !s.diag.trend.is_empty() {body=body.child(trend(s,width));}
    let fps=|key:&str,n:f32|if status.has(key) {format!("{n:.1} FPS")} else {"Not reported".into()};
    let dynamic=status.dynamic_mode;
    let applied=if dynamic && status.dynamic_running_multiplier>0 {status.dynamic_running_multiplier} else {status.applied_multiplier};
    let mismatch=!dynamic && applied>0 && status.desired_multiplier>0 && applied!=status.desired_multiplier;
    let maximum=if status.dynamic_max_multiplier==0 && status.has("dynamicMaxMultiplier") {"Driver default".into()} else {multiplier(status.dynamic_max_multiplier)};
    let dynamic_label=if !status.has("dynamicMode") && !status.has("mode") && !status.has("appliedMode") {"Unknown"} else if dynamic {"On"} else {"Off"};
    body=body.child(facts(s,vec![
        ("Real FPS",fps("realFpsMilli",status.real_fps),second()),("DLSS FPS",fps("dlssFpsMilli",status.dlss_fps),accent()),
        ("Requested",multiplier(status.desired_multiplier),ink()),(if dynamic {"Running multiplier"} else {"Applied multiplier"},multiplier(applied),if mismatch {warn()} else {ink()}),
        ("Dynamic",dynamic_label.into(),ink()),("Safe maximum",multiplier(status.safe_maximum_multiplier),ink()),
        ("Dynamic max",maximum,ink()),("Runtime ceiling",multiplier(status.dynamic_max_ceiling),ink()),
        ("Patch route",status.patch_route.clone(),ink()),("NVIDIA profile",status.nvidia_profile_name.clone(),ink()),
    ],two));
    if status.dynamic_max_restart_required {body=body.child(caution("Restart the game to apply the new dynamic ceiling."));}
    if mismatch {body=body.child(caution("The applied multiplier differs from the requested value. Check Runtime for the bridge result."));}
    body
}

fn filtered_log(s:&UiState,raw:&str) -> El {
    let excerpt=s.diag.page==Page::Excerpt;
    let prompt=if excerpt {"Find in excerpt"} else {"Find in this log"};
    let needle=s.diag.search.text.trim().to_lowercase();
    let lines=raw.lines().filter(|l|needle.is_empty() || l.to_lowercase().contains(&needle)).collect::<Vec<_>>();
    let count=format!("{} of {} lines",lines.len(),raw.lines().count());
    let search=row().grow(1.0).shrink().min_w(0.0).gap(8.0).items_center().h(36.0).px(10.0).fill(elevated()).radius(8.0).border(1.0,line_strong())
        .child(icons::glyph(icons::SEARCH,16.0,muted()))
        .child(text_input(&s.diag.search,BODY).key("log-search").label(prompt).placeholder(prompt,muted()).align_y(Align::Center)
            .grow(1.0).shrink().min_w(0.0).h(32.0).px(0.0).fill(Color::TRANSPARENT).border(0.0,Color::TRANSPARENT).color(ink())
            .on_edit(|s:&mut UiState|&mut s.diag.search))
        .child(settings_view::action("log-clear","Clear log search").size(21.0,21.0).center().child(icons::glyph(icons::X,14.0,muted()))
            .on_press(|s:&mut UiState,tx:&mut Tx|{s.diag.search.replace_text("");tx.focus("log-search",false);}));
    let mut area=col().key("log-lines").w_full().min_h(150.0).max_h(280.0).scroll(ScrollSpec{stick_bottom:false})
        .fill(bg()).border(1.0,line_strong()).radius(9.0).clip_rounded(9.0).padding(12.0).gap(9.0);
    if lines.is_empty() {area=area.child(text(if raw.is_empty() {"Empty log"} else {"No matching lines"}).font(BODY).color(muted()));}
    else if excerpt {
        for line in lines {
            let highlight=line.contains("result=0x80070057") || line.contains("game_inputs_loaded");
            area=area.child(text(line).font(MONO.lh(18.0)).color(if highlight {warn()} else {soft()}).selectable(true).wrap().w_full());
        }
    } else {area=area.child(text(lines.join("\n")).font(MONO.lh(17.0)).color(soft()).wrap().selectable(true).w_full());}
    col().w_full().gap(12.0).child(row().w_full().items_center().gap(12.0).child(search).child(text(count).font(BODY_12).color(muted()))).child(area)
}

fn log_page(s:&UiState,two:bool) -> El {
    let d=&s.diag;
    let tools=row().w_full().gap(8.0).items_center().flex_wrap()
        .child(widgets::button_with_icon("open-logs","Open logs",Secondary,false,false,Some(icons::glyph(icons::FOLDER,16.0,soft()))).on_press(diagnostics_state::choose_logs))
        .child(widgets::button_with_icon("logs-copy","Copy",Ghost,false,d.log_text.is_empty(),Some(icons::glyph(icons::COPY,16.0,soft()))).on_press(diagnostics_state::copy_log))
        .child(widgets::button_with_icon("logs-open-folder","Open folder",Ghost,false,false,Some(icons::glyph(icons::FOLDEROPEN,16.0,soft()))).on_press(UiState::start_open_work_folder));
    let mut logs=col().w_full().gap(14.0).child(tools);
    if d.files_loading {return logs.child(settings_view::notice("Reading logs..."));}
    if let Some(error)=&d.files_error {return logs.child(result("Cannot read logs",error,warn()));}
    if d.files.is_empty() {return logs.child(result("No session logs","Log files appear after the game has run with logging enabled. You can also open local log files.",second()));}
    let mut list=col().max_h(320.0).scroll(ScrollSpec{stick_bottom:false}).radius(10.0).clip_rounded(10.0).border(1.0,line_strong()).fill(raised());
    for (i,file) in d.files.iter().enumerate() {
        let selected=d.selected_log.as_ref()==Some(&file.path);
        let path=file.path.clone();
        if i>0 {list=list.child(separator());}
        list=list.child(col().w_full().key(format!("log-file-{i}")).role("button").label(file.name.clone()).focusable(true).press_on_return()
            .gap(6.0).px(12.0).py(11.0).fill(if selected {hover()} else {Color::TRANSPARENT}).hover_fill(hover())
            .child(text(&file.name).font(BODY_MED).color(if selected {ink()} else {soft()}).w_full().truncate().help(file.name.clone()))
            .child(text(format!("{} / {}",format_bytes(file.size_bytes),relative_time(file.modified))).font(BODY_12).color(muted()))
            .on_press(move |s:&mut UiState|diagnostics_state::open_log(s,path.clone())));
    }
    let mut viewer=col().min_w(0.0).gap(7.0);
    if d.log_loading {viewer=viewer.child(settings_view::notice("Reading log..."));}
    else if let Some(error)=&d.log_error {viewer=viewer.child(caution(error));}
    else {
        viewer=viewer.child(filtered_log(s,&d.log_text));
        if let Some(path)=&d.selected_log {viewer=viewer.child(text(super::format::middle_truncate(path,64)).font(BODY_12).color(muted()).truncate().w_full().help(path.clone()));}
    }
    logs=logs.child(if two {row().w_full().gap(14.0).items_start().child(list.w(230.0)).child(viewer.grow(1.0).shrink())}
        else {col().w_full().gap(12.0).child(list.w_full()).child(viewer.w_full())});
    logs.child(settings_view::notice("Showing up to the last 256 KiB of each log. Nothing is uploaded."))
}

fn details(s:&UiState,game:&GameEntry,run:&Run,wide:bool) -> El {
    let mut left=vec![("Recorded",session_view::when(run),ink()),("FPS samples",run.readings.len().to_string(),ink())];
    if let Some(mode)=&run.requested {left.push(("Requested mode",mode.clone(),ink()));}
    if let Some(api)=&run.graphics {left.push(("Graphics",api.clone(),ink()));}
    if let Some(file)=&run.log {left.push(("Log file",file.clone(),ink()));}
    let mut body=col().w_full().gap(16.0);
    let mut columns=if wide {row().w_full()} else {col().w_full()};
    let section=|title:&str,items| {
        let panel=col().gap(9.0).child(text(title).font(TITLE).color(ink())).child(facts(s,items,false));
        if wide {panel.w(0.0).grow(1.0)} else {panel.w_full()}
    };
    columns=columns.gap(16.0).child(section(if run.example {"Example session"} else {"Recorded session"},left));
    if let Some(f)=&run.failure {
        let stages=f.stages.iter().map(|(k,v)|(k.as_str(),v.clone(),if k==f.title {warn()} else {ink()})).collect();
        body=body.child(columns.child(section("Recorded checks",stages))).child(result(f.title,f.reason,warn()))
            .child(settings_view::notice("The failure excerpt does not give a reliable average frame rate or latency."));
    } else if !run.readings.is_empty() {
        let avg=run.average();
        let fps=|v:f32|format!("{v:.1} FPS");
        let metrics=vec![("Drawn by the game",fps(avg.rendered),second()),("Added by frame generation",fps((avg.displayed-avg.rendered).max(0.0)),ink()),
            ("Total displayed",fps(avg.displayed),accent()),("Latency",avg.latency.map_or_else(||"Not measured".into(),|ms|format!("{ms:.1} ms")),ink())];
        body=body.child(columns.child(section(if run.example {"Example averages"} else {"Session averages"},metrics)));
        if avg.displayed>avg.rendered && avg.rendered>0.0 {
            body=body.child(result(&format!("Why {:.0} FPS can still feel like {:.0} FPS",avg.displayed,avg.rendered),
                &format!("The game draws a new picture about every {:.1} milliseconds. The display can show a change about every {:.1} milliseconds. Generated frames cannot respond to a new button press.",1000.0/avg.rendered,1000.0/avg.displayed),second()));
        }
    } else {body=body.child(columns).child(settings_view::notice("The log contains no frame rate samples."));}
    let current=if game.install.is_none() {"Mod not installed".into()} else if let Some(f)=s.settings.saved.as_ref().filter(|_|s.settings.game_id.as_ref()==Some(&game.id)) {
        match f.mode.as_str() {"dynamic"=>"Dynamic".into(),"follow"=>"Follow game".into(),_ if f.multiplier==1=>"Off".into(),_=>format!("Fixed {}x",f.multiplier)}
    } else {"Unavailable".into()};
    body.child(settings_view::notice(format!("Current profile: {current}. Changes here do not affect the recorded session.")))
}

fn close(s:&mut UiState,_:&mut Tx) {
    s.tab=WorkspaceTab::Overview;
    s.sessions.cursor=None;
    s.sessions.rescan=true;
    s.diag.active=false;
    s.diag.log_ticket=s.diag.log_ticket.wrapping_add(1);
    s.diag.files_ticket=s.diag.files_ticket.wrapping_add(1);
    diagnostics_state::disconnect(s);
    if std::mem::take(&mut s.diag.back_to_mod) {s.panel=Some(Panel::Install);}
}

pub(super) fn dialog(s:&UiState,game:&GameEntry,window:f32,screen:f32,titlebar:f32,trailing:f32) -> El {
    let width=(window*0.94).min(802.0);
    let pad=if width<640.0 {20.0} else {24.0};
    let inner=width-2.0*pad-2.0;
    let clearance=if (window-width)*0.5<trailing {titlebar+1.0} else {0.0};
    let height=(screen*0.92).min(704.0).min(screen-clearance-16.0).round();
    let offset=(clearance-(screen-height)*0.5).max(0.0).ceil();
    let short=height<510.0;
    let header_h=2.0*pad+if short {48.0} else {90.0};
    let run=s.sessions.runs.get(&game.id).filter(|r|r.log.is_some() || !r.readings.is_empty() || r.failure.is_some());
    let failed=run.and_then(|r|r.failure.as_ref());
    let page=match s.diag.page {Page::Details if run.is_none()=>Page::Overview,Page::Excerpt if failed.is_none()=>Page::Overview,p=>p};
    let history=matches!(page,Page::Overview|Page::Details|Page::Excerpt);
    let mut head=col().w_full().h(header_h).padding(pad).pr(pad+45.0).justify_between().child(dashboard::backdrop(s,game,width,header_h))
        .child(row().items_center().gap(7.0).child(icons::glyph(icons::ACTIVITY,17.0,accent())).child(text("Session diagnostics").font(BODY_MED).color(soft())))
        .child(text(&game.name).font(TextStyle::new(if short {20.0} else {28.0},625.0).tracking(-0.7)).color(ink()).w_full().truncate());
    if !short {
        let caption=if history {run.map_or_else(||"No session recorded".to_owned(),session_view::when)} else if page==Page::Logs {"Session logs".into()} else {"Status monitor / Read only".into()};
        head=head.child(text(caption).font(BODY).color(soft()));
    }
    head=head.child(settings_view::action("diagnostics-x","Close diagnostics").pin(None,Some(pad),Some(pad),None)
        .size(33.0,33.0).radius(17.0).fill(dock()).center().child(icons::glyph(icons::X,21.0,soft())).on_press(close));
    let mut nav=row().w_full().px(pad).gaps(0.0,if inner<700.0 {12.0} else {18.0}).flex_wrap().items_center();
    for (tab,label,glyph) in [(Page::Overview,"Overview",icons::ACTIVITY),(Page::Details,"Run details",icons::INFO),
        (Page::Excerpt,"Log excerpt",icons::CLIPBOARDCHECK),(Page::Live,"Live status",icons::GAUGE),
        (Page::Runtime,"Runtime",icons::CPU),(Page::Latency,"Latency",desk::CLOCK),(Page::Logs,"Logs",icons::FOLDER)] {
        if (tab==Page::Details && run.is_none()) || (tab==Page::Excerpt && failed.is_none()) {continue;}
        let active=tab==page;
        let item=widgets::tab(format!("diag-{tab:?}"),label,(inner>=700.0).then_some(glyph),active)
            .h(if inner<700.0 {34.0} else {46.0})
            .on_press(move |s:&mut UiState| {s.diag.page=tab;s.diag.search.replace_text("");s.sessions.cursor=None;});
        nav=nav.child(item);
    }
    let body=match page {
        Page::Overview if run.is_none()=>col().w_full().gap(15.0)
            .child(result("No session recorded","Missing data does not mean frame generation failed.",second()))
            .child(settings_view::notice(if game.install.is_some() {"Enable Write log file before restarting the game."} else {"Install the mod beside the game executable before launching."}))
            .child(row().w_full().gap(9.0).child(widgets::button("diag-open-logs","Open logs",Secondary,false,false).on_press(|s:&mut UiState|s.diag.page=Page::Logs))
                .child(widgets::button("diag-open-live","Live status",Secondary,false,false).on_press(|s:&mut UiState|s.diag.page=Page::Live))),
        Page::Overview=>session_view::summary(s,run,game.install.is_some(),true,inner,324.0),
        Page::Details=>run.map_or_else(el,|r|details(s,game,r,inner>=650.0)),
        Page::Excerpt=>filtered_log(s,failed.map_or("",|f|f.excerpt.as_str())),
        Page::Logs=>log_page(s,inner>=650.0),
        _=>telemetry(s,inner),
    };
    let mut foot=row().w_full().h(if short {54.0} else {68.0}).px(pad).gap(10.0).items_center().fill(raised());
    if history {
        foot=foot.child(if run.is_some() {widgets::button_with_icon("diag-report","Copy report",Ghost,short,false,Some(icons::glyph(icons::COPY,16.0,soft()))).on_press(session_view::copy_report)}
            else {widgets::button("diag-files","Game files",Ghost,short,false).on_press(|s:&mut UiState,tx:&mut Tx|{close(s,tx);s.panel=Some(Panel::Files);})});
    }
    foot=foot.child(el().grow(1.0)).child(if s.diag.back_to_mod {widgets::button("diag-back","Back to mod",Secondary,short,false).on_press(close)}
        else {widgets::button("diag-settings","Game settings",Secondary,short,false).on_press(|s:&mut UiState,tx:&mut Tx|{close(s,tx);s.tab=WorkspaceTab::Settings;})})
        .child(widgets::button("diag-close","Close",Primary,short,false).on_press(|s:&mut UiState,tx:&mut Tx|{
            if s.diag.back_to_mod {super::install_panel::discard(s);s.diag.back_to_mod=false;}
            close(s,tx);
        }));
    let panel=col().key("diagnostics-dialog").size(width,height).radius(16.0).clip_rounded(16.0).fill(dock()).border(1.0,line_strong())
        .modal_tx(true,close).on_escape(close).focus_return("tab-Diagnostics")
        .child(head).child(nav).child(hairline(line()).w_full())
        .child(super::motion::fade(col(),0.18,0.61,0.0).key(format!("diagnostics-scroll-{page:?}")).w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec{stick_bottom:false})
            .child(col().w_full().padding(pad).child(body)))
        .child(separator()).child(foot);
    super::motion::modal(el().key("diagnostics-backdrop").pin(Some(0.0),Some(0.0),Some(0.0),Some(0.0)).pt(offset*2.0).center(),c("#030610").alpha(0.75),panel)
}
