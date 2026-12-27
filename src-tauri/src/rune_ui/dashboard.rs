use rune::{canvas, col, el, hairline, row, text, text_input, Color, El, PopupItem, PopupMenu, ScrollSpec, Shape, ShapeGradient, SurfaceFit, Tx};
use rune::tok::TextStyle;
use crate::model::{GameEntry, GameSettings};
use super::{artwork, diagnostics_state, icons, notes, session_view, widgets};
use super::drafts::quick as change;
use super::picker::{Picker,Trigger};
use super::state::{Panel, UiState, WorkspaceTab};
use super::theme::*;

const LABEL: TextStyle = TextStyle::new(13.0, 490.0);
const COPY: TextStyle = TextStyle::new(14.0, 500.0);
pub(super) const TUNE: &str = "M3 7H6 M3 17H9 M18 17H21 M15 7H21 M6 7C6 6.06812 6 5.60218 6.15224 5.23463C6.35523 4.74458 6.74458 4.35523 7.23463 4.15224C7.60218 4 8.06812 4 9 4C9.93188 4 10.3978 4 10.7654 4.15224C11.2554 4.35523 11.6448 4.74458 11.8478 5.23463C12 5.60218 12 6.06812 12 7C12 7.93188 12 8.39782 11.8478 8.76537C11.6448 9.25542 11.2554 9.64477 10.7654 9.84776C10.3978 10 9.93188 10 9 10C8.06812 10 7.60218 10 7.23463 9.84776C6.74458 9.64477 6.35523 9.25542 6.15224 8.76537C6 8.39782 6 7.93188 6 7Z M12 17C12 16.0681 12 15.6022 12.1522 15.2346C12.3552 14.7446 12.7446 14.3552 13.2346 14.1522C13.6022 14 14.0681 14 15 14C15.9319 14 16.3978 14 16.7654 14.1522C17.2554 14.3552 17.6448 14.7446 17.8478 15.2346C18 15.6022 18 16.0681 18 17C18 17.9319 18 18.3978 17.8478 18.7654C17.6448 19.2554 17.2554 19.6448 16.7654 19.8478C16.3978 20 15.9319 20 15 20C14.0681 20 13.6022 20 13.2346 19.8478C12.7446 19.6448 12.3552 19.2554 12.1522 18.7654C12 18.3978 12 17.9319 12 17Z";
use icons::{GAMEPAD,PULSE};

fn button(key: &str, title: &str) -> El {
    row().key(key.to_owned()).label(title.to_owned()).role("button")
        .focusable(true).press_on_return().items_center().justify_center().gap(9.0)
}

fn icon_button(key: &str, title: &str, icon: &str, size: f32) -> El {
    button(key,title).size(size,size).help(title.to_owned()).fill(elevated().alpha(0.9))
        .border(1.0,c("#404855")).hover_fill(hover()).radius(8.0)
        .child(icons::glyph(icon,match key {"return"=>22.0,"game-launch"=>20.0,_=>16.0},soft()))
}

fn dot() -> El { el().size(3.0,3.0).radius(1.5).fill(dim()) }

pub(super) fn backdrop(state: &UiState, game: &GameEntry, width: f32, height: f32) -> El {
    let mut art=el().absolute(0.0,0.0).size(width,height).fill(c("#1c2531")).instant_changes();
    let photo=|app| {
            let image=artwork::current(state,app)?.hero.as_ref()?;
            let [w,h]=image.size()?;
            let header=height<160.0;
            let frame=if header || width<620.0 {width} else {width*1.14};
            let scale=(frame/w as f32).max(height/h as f32);
            let (dw,dh)=(w as f32*scale,h as f32*scale);
            let crop=[(frame-dw)*0.5,(height-dh)*if header {0.23} else {0.34},dw,dh];
            Some(el().absolute(0.0,0.0).size(width,height).pixels_wrap(image.pixels(),crop,rune::PixelsWrap::Extend))
    };
    let current=photo(game.app_id);
    if let Some(t)=state.reveal.exposure.filter(|_|!state.prefs.still && !state.reveal.system_still.get()) {
        if let Some(old)=photo(state.reveal.previous) {
            art=art.child(old.opacity(if current.is_some() {1.0} else {1.0-t}));
        }
        if let Some(new)=current {art=art.child(super::motion::develop(new,t,width,height));}
    } else if let Some(new)=current {art=art.child(new);}
    else if state.art_request.is_some() && !state.prefs.still && !state.reveal.system_still.get() {
        if let Some(old)=photo(state.reveal.image) {art=art.child(old);}
    }
    let rect=[[0.0,0.0],[width,0.0],[width,height],[0.0,height]];
    let shade=Shape::new().view_box(width,height)
        .fill_gradient(rect,ShapeGradient::linear([0.0,0.0],[width,0.0], [
            (0.0,c("#0d1118").alpha(0.98)),(0.14,c("#0d131c").alpha(0.92)),
            (0.35,c("#101927").alpha(0.76)),(0.65,c("#12253a").alpha(0.06)),(1.0,c("#102139").alpha(0.3))]))
        .fill_gradient(rect,ShapeGradient::linear([0.0,height],[0.0,0.0], [
            (0.0,bg()),(0.08,bg().alpha(0.88)),(0.24,bg().alpha(0.3)),(0.55,bg().alpha(0.0))]));
    art.child(canvas(shade).size(width,height))
}

fn hero(state:&UiState, game:&GameEntry, width:f32, height:f32, inset:f32,window:f32,short:bool) -> El {
    let compact=width<550.0;
    let narrow=window<=1080.0;
    let installed=game.install.is_some();
    let info=&game.compat;
    let api=super::assessment::api(info);
    let mut meta=row().items_center().gap(if compact {6.0} else {11.0})
        .child(icons::glyph(GAMEPAD,21.0,soft()))
        .child(text(if game.source=="manual" {"Manual"} else {"Steam"}).font(LABEL).color(soft()));
    if !compact {
        meta=meta.child(dot()).child(text(api).font(LABEL).color(soft()));
        if info.bits>0 && window>1120.0 {meta=meta.child(dot()).child(text(format!("{}-bit",info.bits)).font(LABEL).color(soft()));}
    }
    let (label,hint,tint)=super::assessment::assessment(game);
    meta=meta.child(button("compatibility","Compatibility").gap(5.0).px(7.0).h(27.0).radius(6.0).fill(dock().alpha(0.76)).help(hint)
        .child(icons::glyph(if tint==success() {icons::CIRCLECHECK} else {icons::INFO},15.0,tint)).child(text(label).font(BODY_12).color(tint))
        .on_press(|s:&mut UiState|s.panel=Some(Panel::Compatibility)));
    if let Some(report)=state.reports.get(game.app_id) {
        let mut badge=button("notes","Community notes").gap(5.0).radius(6.0).px(7.0).h(27.0)
            .fill(dock().alpha(0.76)).child(icons::glyph(icons::MESSAGESQUARETEXT,15.0,second()))
            .help(report.verdict.clone()).on_press(|s:&mut UiState|s.panel=Some(Panel::Community));
        if window>1120.0 { badge=badge.child(text(notes::verdict_label(&report.verdict)).font(BODY_12).color(second())); }
        meta=meta.child(badge);
    }
    let title_size=(width*0.035).clamp(24.0,46.0);
    let title_h=if short {(height*0.293).min(82.0)} else {(height*0.32).min(132.0)};
    let title=col().justify_center().h(title_h).w_full().child(
        if let Some((logo,ratio))=artwork::current(state,game.app_id).and_then(|b|b.logo.as_ref()) {
            let logo_w=((width-2.0*inset)*if compact {0.64} else {0.46}).min(title_h*ratio);
            super::motion::fade(el().key("wordmark").role("img").label(game.name.clone()).size(logo_w,logo_w/ratio).pixels_fit(logo,SurfaceFit::Fit),0.0,0.78,0.0)
        } else {
            text(&game.name).font(TextStyle::new(title_size,595.0).tracking(-title_size*0.043)).color(ink()).truncate().w_full()
        });
    let status=match &game.install {
        Some(record)=>format!("Mod {} installed",record.version.as_deref().unwrap_or("version unknown")),
        None=>"Mod not installed".into(),
    };
    let exe=game.exe_path.as_deref().and_then(|p|p.rsplit(['/', '\\']).next()).unwrap_or("Choose executable");
    let install=row().w_full().items_center().gap(if compact {7.0} else {12.0})
        .child(row().gap(7.0).items_center().child(icons::glyph(if installed {icons::CIRCLECHECK} else {icons::INFO},16.0,if installed {success()} else {muted()}))
            .child(text(status).font(if narrow {BODY_12} else {COPY}).color(soft())))
        .child(widgets::vline())
        .child(button("executable","Game executable").shrink().min_w(0.0).px(9.0).h(30.0).radius(6.0).fill(dock().alpha(0.73))
            .border(1.0,line_strong()).hover_fill(c("#25303f")).hover_border(c("#677486")).help(game.exe_path.clone().unwrap_or_default())
            .child(icons::glyph(icons::FILE,16.0,soft())).child(text(exe.to_string()).font(BODY_12.mono()).color(soft()).shrink().truncate())
            .child(icons::glyph(icons::CHEVRONDOWN,13.0,muted())).on_press(|s:&mut UiState|s.panel=Some(Panel::Executable)));
    let action=if installed {"Manage mod"} else {"Install mod"};
    let size=if compact {38.0} else if short {40.0} else {44.0};
    let mut tools=row().items_center().gap(if compact {6.0} else {10.0})
        .child(button("game-install",action).h(size).px(if compact {12.0} else if narrow {15.0} else {22.0}).radius(8.0)
            .fill(accent()).hover_fill(accent_hover())
            .child(icons::stroke(if installed {icons::WRENCH} else {icons::UPDATE},19.0,2.0,accent_ink()))
            .child(text(action).font(TextStyle::new(if narrow {13.0} else {14.5},620.0).tracking(-0.2)).color(accent_ink()))
            .on_press(|s:&mut UiState|s.panel=Some(Panel::Install)));
    if installed {
        let mut undo=icon_button("game-undo","Uninstall",icons::TRASH,size);
        if !compact { undo=undo.w(if narrow {106.0} else {122.0}).child(text("Uninstall").font(TextStyle::new(if narrow {13.0} else {14.5},550.0).tracking(-0.2)).color(ink())); }
        tools=tools.child(undo.disabled(state.scanning || state.install_busy.is_some()).on_press(|s:&mut UiState|s.request_undo()));
    }
    tools=tools.child(icon_button("game-launch","Launch",icons::PLAY,size).disabled(state.launching).on_press(super::management::review_launch))
        .child(icon_button("game-folder","Open folder",icons::FOLDER,size).disabled(state.opening).on_press(|s:&mut UiState|s.start_open_folder()));
    let id=game.id.clone();
    let identity=col().key(format!("identity-{id}")).w_full()
        .child(meta).child(el().h(if short {10.0} else {14.0})).child(title).child(el().h(if short {10.0} else {16.0})).child(install).child(el().h(if short {16.0} else {24.0})).child(tools);
    col().key("game-header").size(width,height).justify_center().px(inset)
        .child(backdrop(state,game,width,height*1.07))
        .child(super::motion::fade(identity,0.52,0.56,0.0))
        .on_visible(move |s:&mut UiState,on:bool,_:&mut Tx|if on {s.ensure_cover(&id)})
}

pub fn editor_header(state:&UiState,game:&GameEntry,width:f32,window_height:f32) -> El {
    let small=width<=560.0;
    let height=if small {74.0} else if width<=850.0 {88.0} else {(window_height*0.13).clamp(98.0,142.0)};
    let mut profile=button("profile-game","Settings files").justify_start().gap(8.0).w_full()
        .child(super::view::art_box(state,game,19.0,19.0,8.0).key("profile-icon").radius(4.0))
        .child(text(&game.name).font(if small {BODY_12} else {LABEL}).color(soft()).truncate().shrink());
    if width>850.0 {
        if let Some(path)=state.selected_exe.as_ref().or(game.exe_path.as_ref()) {
            let exe=path.rsplit(['/', '\\']).next().unwrap_or(path);
            profile=profile.child(dot()).child(text(exe).font(BODY_12.mono()).color(c("#b7c3d6")).max_w(width*0.21).truncate().shrink());
        }
    }
    let guide=state.settings.editor.guide.is_some();
    let name=if guide {"Guided setup"} else {"Game settings"};
    let mut head=row().key("editor-header").w_full().h(height).items_center().gap(if small {9.0} else if width<=850.0 {12.0} else {17.0}).px(if small {16.0} else {23.0})
        .child(backdrop(state,game,width,height))
        .child(icon_button("return","Back to overview",icons::BACK,if small {33.0} else {38.0}).radius(19.0)
            .disabled(state.settings.saving).on_press(super::drafts::back))
        .child(col().grow(1.0).shrink().min_w(0.0).gap(if small {4.0} else {7.0}).child(text(name).font(TextStyle::new(if small {18.0} else {24.0},600.0)).color(ink()))
            .child(super::motion::fade(col().key(format!("profile-{}",game.id)).w_full().child(profile.on_press(|s:&mut UiState|s.panel=Some(Panel::SettingsFiles))),0.0,0.65,0.0)));
    if state.tab==WorkspaceTab::Settings {
        let icon=if guide {icons::X} else {super::wizard_view::COMPASS};
        head=head.child(widgets::button_with_icon("guide",if guide {"Exit setup"} else {"Guided setup"},widgets::ButtonKind::Secondary,small,state.settings.form.is_none() || state.settings.saving,(!small).then(||icons::glyph(icon,17.0,ink())))
            .h(if small {35.0} else {38.0}).px(if small {10.0} else {14.0}).fill(c("#151a22").alpha(0.93))
            .on_press(move |s:&mut UiState|if guide {super::wizard_state::close(s)} else {super::wizard_state::open(s)}));
    }
    head
}

#[derive(Clone,Copy,PartialEq)]
enum Pick { Target, Maximum, Limit, Sync }

fn picker(state:&UiState,kind:Pick,f:&GameSettings,disabled:bool,short:bool) -> El {
    let (key,title,value)=match kind {
        Pick::Target=>("target","Target FPS",if f.dynamic_lock_to_refresh_rate {0} else {f.dynamic_custom_target_frame_rate}),
        Pick::Maximum=>("maximum","Maximum multiplier",f.dynamic_max_multiplier),
        Pick::Limit=>("limit","Frame limit",f.reflex_frame_limit_fps),
        Pick::Sync=>("vsync","VSync",f.vsync_mode),
    };
    let display=move |v:u32| match (kind,v) {
        (Pick::Target,0)=>"Display refresh".into(), (Pick::Maximum,0)=>"Driver default".into(),
        (Pick::Maximum,n)=>format!("Up to {n}x"), (Pick::Sync,0)=>"Game default".into(),
        (Pick::Sync,2)=>"On".into(), (Pick::Sync,_)|(Pick::Limit,0)=>"Off".into(),
        (_,n)=>format!("{n} FPS"),
    };
    let locked=kind==Pick::Limit && f.mode=="dynamic";
    let open=super::picker::is_open(state,key);
    let caption=if locked {"Uses dynamic target".into()} else {display(value)};
    let mut face=row().items_center().justify_between().gap(7.0).min_w(if short {138.0} else {143.0}).h(if short {29.0} else {33.0}).px(10.0).radius(7.0)
        .child(super::motion::value(text(&caption).font(TextStyle::new(13.0,480.0)).color(if locked {muted()} else {ink()}),&format!("{key}-{caption}")));
    if !locked {face=face.fill(c("#1b2029")).group_fill(c("#242b36")).border(1.0,if open {accent()} else {c("#353d49")})
        .group_border(if open {accent()} else {c("#4a5667")}).child(icons::glyph(icons::CHEVRONDOWN,16.0,if open {accent()} else {muted()}));}
    button(key,title).role("combobox").expanded(open).hover_group().w_full().justify_between().disabled(disabled||locked)
        .child(text(title).font(COPY).color(soft()).shrink().truncate()).child(face)
        .picker(move |s:&mut UiState,tx:&mut Tx| {
            let options:&[u32]=match kind {Pick::Sync=>&[0,1,2],Pick::Maximum=>&[0,2,3,4,5,6],_=>&[0,60,90,120,144,165,180,240,360]};
            let mut menu=PopupMenu::new();
            for &v in options {menu=menu.item(PopupItem::new(v.to_string(),display(v)).checked(value==v));}
            if matches!(kind,Pick::Target|Pick::Limit) {menu=menu.item(PopupItem::new("custom","Custom...").checked(!options.contains(&value)));}
            Picker::new(menu,key,move |s:&mut UiState,choice:Option<&str>,tx:&mut Tx| {
                if choice==Some("custom") {
                    s.quick_fps.replace_text(if value==0 {"120".into()} else {value.to_string()});
                    s.panel=Some(Panel::CustomFps(kind==Pick::Target));
                } else if let Some(v)=choice.and_then(|id| id.parse().ok()) { set_value(s,tx,kind,v); }
            }).show(s,tx);
        })
}

fn set_value(s:&mut UiState,tx:&mut Tx,kind:Pick,v:u32) {
    change(s,tx,|f|match kind {
        Pick::Target=>{f.dynamic_lock_to_refresh_rate=v==0; f.dynamic_target_frame_rate=v; if v>0 {f.dynamic_custom_target_frame_rate=v;}},
        Pick::Maximum=>f.dynamic_max_multiplier=v,
        Pick::Limit=>f.reflex_frame_limit_fps=v,
        Pick::Sync=>f.vsync_mode=v,
    });
}

pub fn custom_fps(state:&UiState,target:bool) -> El {
    let value=state.quick_fps.text.trim().parse::<u32>().ok().filter(|v| (1..=1000).contains(v));
    col().w_full().gap(12.0).child(text("Frames per second (1 to 1000)").font(COPY).color(soft()))
        .child(text_input(&state.quick_fps,COPY).key("custom-fps").label("Frames per second").w_full().h(38.0).px(10.0).fill(bg()).color(ink()).radius(7.0).border(1.0,line_strong()).on_edit(|s:&mut UiState|&mut s.quick_fps))
        .child(widgets::button("fps-apply","Apply",widgets::ButtonKind::Primary,false,value.is_none()).on_press(move |s:&mut UiState,tx:&mut Tx| {
            if let Some(n)=value {s.panel=None;set_value(s,tx,if target {Pick::Target} else {Pick::Limit},n);}
        }))
}

fn tuning(state:&UiState, width:f32, height:f32) -> El {
    let short=height<320.0;
    let slot_h=if short {71.0} else {84.0};
    let fallback=GameSettings::default();
    let f=state.settings.saved.as_ref().unwrap_or(&fallback);
    let disabled=state.settings.saved.is_none() || state.settings.saving;
    let off=f.mode=="fixed" && f.multiplier==1;
    let remembered=state.selected_id.as_ref().and_then(|id|state.previous_mode.get(id));
    let mode=if off {remembered.map_or("fixed",|v| v.0.as_str())} else {&f.mode};
    let rate=if off {remembered.map_or(2,|v|v.1)} else {f.multiplier.max(2)};
    let narrow=width<336.0;
    let toggle=button("enabled","Frame generation").role("switch").disabled(disabled).gap(if narrow {6.0} else {9.0})
        .child(text("DLSS-G").font(if narrow {SMALL_11} else {LABEL}).color(muted()))
        .checked(!off).child(if narrow {super::motion::track(!off,35.0,20.0)} else {super::motion::switch(!off,false)})
        .on_press(move |s:&mut UiState,tx:&mut Tx| {
            let Some(id)=s.selected_id.clone() else {return};
            let prev=s.previous_mode.get(&id).cloned().unwrap_or(("fixed".to_owned(),2));
            if !off {if let Some(current)=&s.settings.saved {s.previous_mode.insert(id,(current.mode.clone(),current.multiplier.max(2)));}}
            change(s,tx,|f| if off {(f.mode,f.multiplier)=prev;} else {f.mode="fixed".into(); f.multiplier=1;});
        });
    let head=row().w_full().h(30.0).items_center().justify_between().child(text("Frame generation").font(TextStyle::new(if width<336.0 {17.0} else {22.0},600.0).tracking(-0.5)).color(ink())).child(toggle);
    let mut modes=row().w_full().h(42.0).items_center().gap(3.0).padding(4.0).fill(c("#0a0d11")).border(1.0,line()).radius(10.0);
    for (id,label) in [("follow","Follow game"),("fixed","Fixed"),("dynamic","Dynamic")] {
        let selected=mode==id;
        modes=modes.child(button(&format!("mode-{id}"),label).role("radio").focus_selected(selected).disabled(disabled || off)
            .w(((width-16.0)/3.0).floor()).h(32.0).radius(6.0).fill(if selected {c("#2a303a")} else {Color::TRANSPARENT}).hover_fill(if selected {c("#2a303a")} else {hover()}).hover_group_pointer()
            .child(text(label).font(if width<335.0 {BODY_12} else {COPY}).color(if selected {ink()} else {muted()}).group_color(ink()))
            .on_press(move |s:&mut UiState,tx:&mut Tx| change(s,tx,|f| { f.mode=id.into(); f.multiplier=rate; })));
    }
    let slot=if off || mode=="follow" {
        col().w_full().h(slot_h).justify_center().gap(6.0)
            .child(text(if off {"Frame generation off"} else {"Game controls the multiplier"}).font(TextStyle::new(15.0,540.0)).color(ink()))
            .child(text(if off {"Only rendered frames will be shown. Your current mode is saved."} else {"Choose Fixed to set it here, or Dynamic to target a frame rate."}).font(LABEL.lh(19.0)).color(muted()).w_full().wrap())
    } else if mode=="dynamic" {
        col().w_full().h(slot_h).justify_between().child(picker(state,Pick::Target,f,disabled,short)).child(picker(state,Pick::Maximum,f,disabled,short))
    } else {
        let mut choices=row().w_full().gap(8.0);
        for n in 2..=6 {
            let selected=rate==n;
            let label=format!("{n}x");
            let face=button(&format!("rate-{n}"),&label).role("radio").focus_selected(selected).disabled(disabled)
                .w((width-32.0)/5.0).h(if short {42.0} else {47.0}).radius(8.0).fill(if selected {c("#242935")} else {elevated()}).hover_fill(if selected {c("#242935")} else {hover()}).hover_group_pointer()
                .border(1.0,if selected {accent()} else {c("#303743")})
                .child(text(label).font(TextStyle::new(if width<336.0 {16.0} else {18.0},560.0)).color(if selected {accent()} else {soft()}).group_color(if selected {accent()} else {ink()}))
                .on_press(move |s:&mut UiState,tx:&mut Tx| change(s,tx,|f| f.multiplier=n));
            choices=choices.child(if selected {super::motion::marks(state,face,n,5.0)} else {face});
        }
        let mut caption=row().w_full().items_center().gap(6.0).child(text("Multiplier").font(COPY).color(soft()))
            .child(button("explain-rate","How the multiplier works").child(icons::glyph(icons::INFO,15.0,muted())).on_press(|s:&mut UiState|s.panel=Some(Panel::Multiplier)));
        if width>304.0 {caption=caption.child(el().grow(1.0)).child(text(format!("Target: 1 rendered + {} generated",rate-1)).font(if width<336.0 {SMALL_11} else {BODY_12}).color(muted()));}
        col().w_full().h(slot_h).justify_center().gap(if short {7.0} else {11.0}).child(caption).child(choices)
    };
    let slot=super::motion::fade(slot.key(if off || mode=="follow" {"mode-note"} else if mode=="dynamic" {"mode-targets"} else {"mode-rates"}),0.24,0.60,0.0);
    let settings=button("tab-Settings","Game settings").hover_group_pointer().w_full().h(if short {32.0} else {38.0}).justify_start().gap(10.0)
        .disabled(state.settings.saving).help(if state.settings.dirty() {"Resume draft settings"} else {"Edit the game profile"})
        .child(icons::glyph(TUNE,18.0,muted())).child(text("Game settings").font(COPY).color(soft()).group_color(accent())).child(el().grow(1.0))
        .child(icons::glyph(icons::RIGHT,16.0,muted())).on_press(|s:&mut UiState|s.tab=WorkspaceTab::Settings);
    col().key("tuning").size(width,height).justify_between().child(head).child(modes).child(slot)
        .child(col().w_full().gap(if short {5.0} else {10.0}).child(picker(state,Pick::Limit,f,disabled,short)).child(picker(state,Pick::Sync,f,disabled,short)))
        .child(col().w_full().child(hairline(line()).w_full()).child(settings))
}

fn session(state:&UiState,game:&GameEntry,width:f32,height:f32) -> El {
    let record=state.sessions.runs.get(&game.id).filter(|r| game.install.is_some() && (r.failure.is_some() || !r.readings.is_empty() || r.log.is_some()));
    let run=record.is_some();
    let action=if run {"View diagnostics"} else {"Review game files"};
    let link_h=if height<320.0 {32.0} else {38.0};
    let mut links=row().w_full().h(link_h).items_center().justify_between()
        .child(button("review-files",action).hover_group_pointer().child(icons::glyph(if run {PULSE} else {icons::FOLDER},18.0,muted())).child(text(action).font(COPY).color(soft()).group_color(accent()))
        .child(icons::glyph(icons::RIGHT,16.0,muted()))
        .on_press(move |s:&mut UiState| if run {open_diagnostics(s,diagnostics_state::Page::Overview)} else {s.panel=Some(Panel::Files)}));
    if record.is_some_and(|r|r.failure.is_some()) {
        let copy=button("copy-run","Copy report").help("Copy report").h(30.0).min_w(26.0).hover_group_pointer()
            .child(icons::glyph(icons::COPY,16.0,muted())).on_press(session_view::copy_report);
        let copy=if width>380.0 {copy.child(text("Copy report").font(LABEL).color(muted()).group_color(ink()))} else {copy};
        links=links.child(copy);
    }
    links=links.child(button("tab-Diagnostics","Live status").hover_group_pointer().child(icons::glyph(PULSE,16.0,second())).child(text("Live status").font(LABEL).color(second()).group_color(ink())).on_press(|s:&mut UiState|open_diagnostics(s,diagnostics_state::Page::Live)));
    let mut head=row().w_full().h(30.0).items_center().justify_between().child(text("Last session").font(TextStyle::new(if width<380.0 {17.0} else {22.0},600.0).tracking(-0.5)).color(ink()));
    if let Some(r)=record {head=head.child(text(session_view::when(r)).font(BODY_12).color(muted()).shrink().truncate());}
    let body=session_view::summary(state,record,game.install.is_some(),false,width,height-31.0-link_h);
    let results=col().key(format!("results-{}",game.id)).size(width,height).child(head).child(body).child(hairline(line()).w_full()).child(links);
    col().key("session").size(width,height).child(super::motion::fade(results,0.48,0.59,0.0).enter_delay(0.035))
}

pub(super) fn open_diagnostics(s:&mut UiState,page:diagnostics_state::Page) {
    s.tab=WorkspaceTab::Diagnostics;
    diagnostics_state::activate(s,page);
}

pub fn view(state:&UiState,game:&GameEntry,width:f32,window:f32,height:f32) -> El {
    let side_by_side=window>900.0;
    let narrow=window<=1080.0;
    let short=side_by_side && height<760.0;
    let inset=if !side_by_side {22.0} else if narrow {width*0.023} else {(window*0.031).clamp(24.0,62.0)}.round();
    let gap=if narrow {width*0.02} else {(window*0.0245).clamp(21.0,54.0)}.round();
    let top=if !side_by_side {270.0} else if short {(height-416.0).min(height*0.36).max(225.0)} else {(height*0.39).min(height-478.0).clamp(265.0,500.0)}.round();
    let room=width-2.0*inset;
    let pad=if short {14.0} else {(height*0.029).clamp(18.0,44.0).round()};
    let bottom=if short {15.0} else {(height*0.034).clamp(22.0,50.0).round()};
    let chrome=if short {86.0} else {(height*0.076).clamp(58.0,70.0).round()+(height*0.047).clamp(35.0,46.0).round()};
    let pane_height=(height-chrome-top-pad-bottom).max(280.0);
    let panels=if side_by_side {
        let lhs=(room*if narrow {0.485} else {0.455}).round()-gap;
        row().w_full().gap(gap).child(tuning(state,lhs,pane_height))
            .child(el().w(1.0).h(pane_height).fill(line()))
            .child(session(state,game,room-lhs-2.0*gap-1.0,pane_height))
    } else {
        col().w_full().gap(24.0).child(tuning(state,room,332.0)).child(hairline(line()).w_full()).child(session(state,game,room,326.0))
    };
    col().key("overview-scroll").w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec{stick_bottom:false})
        .child(hero(state,game,width,top,inset,window,short)).child(col().w_full().px(inset).pt(pad).pb(bottom).child(panels))
}
