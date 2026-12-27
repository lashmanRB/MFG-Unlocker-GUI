use std::sync::OnceLock;
use super::picker::{Picker,Trigger};
use rune::{col,el,hairline,row,text,text_input,Align,Color,Drag,El,Key,Phase,Pixels,PixelsWrap,ScrollSpec,Tx};
use rune::tok::TextStyle;
use super::prefs::{self,DragSpeed,Grain};
use super::state::{Sort,UiState};
use super::settings_view::{action,select_field};
use super::{icons,settings_controls,widgets};
use super::theme::*;
use widgets::ButtonKind::{Primary,Secondary};

const LABEL:TextStyle=TextStyle::new(14.0,560.0);
use super::{dashboard::TUNE,icons::{EYE,GEAR}};

fn tile(size:u32,strength:f64) -> Pixels {
    let mut seed=17701u32;
    let mut bytes=Vec::with_capacity((size*size*4) as usize);
    for _ in 0..size*size {
        seed=seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let n=(f64::from(seed)/2147483648.0-1.0)*strength;
        let shade=if n>0.0 {255} else {0};
        let alpha=if n>0.0 {n} else {-7.0*n};
        bytes.extend_from_slice(&[shade,shade,shade,alpha.round() as u8]);
    }
    Pixels::from_rgba(size,size,bytes)
}

pub(super) fn texture(base:El,grain:Grain,pitch:f32) -> El {
    static FINE:OnceLock<Pixels>=OnceLock::new();
    static MEDIUM:OnceLock<Pixels>=OnceLock::new();
    static STRONG:OnceLock<Pixels>=OnceLock::new();
    let image=match grain {
        Grain::Off=>return base,
        Grain::Fine=>FINE.get_or_init(||tile(320,3.5)),
        Grain::Medium=>MEDIUM.get_or_init(||tile(160,6.0)),
        Grain::Strong=>STRONG.get_or_init(||tile(160,10.0)),
    };
    base.pixels_wrap(image,[0.0,0.0,pitch,pitch],PixelsWrap::Repeat)
}

fn block(s:&UiState) -> El {
    texture(col().w_full().px(16.0).fill(raised()).border(1.0,line_strong()).radius(12.0),s.prefs.grain,160.0)
}

fn field(title:&str,hint:&str,widget:El) -> El {
    row().w_full().gap(20.0).items_center().min_h(72.0).py(14.0)
        .child(col().grow(1.0).min_w(0.0).shrink().gap(4.0).pr(if title=="Workspace zoom" {25.0} else {0.0})
            .child(text(title).font(LABEL).color(ink()))
            .child(text(hint).font(BODY.lh(18.5)).color(c("#abb7c8")).wrap().w_full()))
        .child(widget)
}

pub(super) fn switch(key:&str,label:&str,on:bool,disabled:bool,change:fn(&mut UiState)) -> El {
    super::motion::switch(on,true).key(key.to_owned()).label(label.to_owned()).role("switch").checked(on).disabled(disabled).focusable(!disabled).press_on_return()
        .on_press(change)
}

fn write(s:&mut UiState,zoom:bool,value:i32) {
    if zoom {s.set_zoom(value.clamp(75,175) as f32/100.0);}
    else {s.preview.practice.replace_text(value.clamp(0,1000).to_string());}
}

fn value(s:&UiState,zoom:bool) -> i32 {
    if zoom {prefs::number(&s.preview.zoom,75,175).unwrap_or((s.zoom*100.0).round() as i32)}
    else {prefs::number(&s.preview.practice,0,1000).unwrap_or(120)}
}

fn spin(s:&UiState,zoom:bool) -> El {
    let (edit,key,label,step)=if zoom {(&s.preview.zoom,"workspace-zoom","Workspace zoom",5)} else {(&s.preview.practice,"practice-value","Practice FPS",1)};
    let mut spin=row().w(186.0).h(38.0).items_center().fill(c("#10141b")).radius(8.0).clip_rounded(8.0).border(1.0,line_strong())
        .child(el().key(format!("drag-{key}")).size(30.0,36.0).center().help("Drag left or right to adjust")
            .child(icons::glyph(settings_controls::DRAG,15.0,muted()))
            .on_drag(move |s:&mut UiState,d:&mut Drag,tx:&mut Tx| {
                if d.phase==Phase::Down {d.data=value(s,zoom) as f32;return;}
                let pixels=if zoom {10.0} else {3.0};
                let delta=if d.cancelled() || d.dx.abs()<4.0 {0} else {(d.dx/(pixels*s.prefs.drag.factor())).trunc() as i32};
                write(s,zoom,d.data as i32+delta*step*if tx.mods().shift {10} else {1});
            }))
        .child(text_input(edit,LABEL).key(key).label(label).grow(1.0).shrink().min_w(0.0).h(34.0).align_y(Align::Center)
            .px(0.0).color(ink()).fill(Color::TRANSPARENT).border(0.0,Color::TRANSPARENT)
            .on_edit(move |s:&mut UiState|if zoom {&mut s.preview.zoom} else {&mut s.preview.practice})
            .on_key(move |s:&mut UiState,e,_| {
                let n=match e.key {Key::Up=>1,Key::Down=>-1,Key::PageUp=>10,Key::PageDown=>-10,_=>return false};
                write(s,zoom,value(s,zoom)+n*step*if e.mods.shift {10} else {1});true
            }));
    if zoom {
        spin=spin.child(action("zoom-percent","Zoom presets").size(30.0,36.0).center().help(format!("UI zoom {}%",value(s,true)))
            .child(text("%").key("zoom-percent-label").font(SMALL).color(muted()))
            .picker(|s:&mut UiState,tx:&mut Tx| {
                Picker::new(super::view::zoom_menu(s.zoom),"zoom-percent",|s:&mut UiState,pick:Option<&str>,_| {
                    if let Some(id)=pick {write(s,true,id.parse().unwrap_or(100));}
                }).show(s,tx);
            }));
    } else {spin=spin.child(text("FPS").font(SMALL).color(muted()).pr(9.0));}
    for (direction,path,title) in [(-1,icons::MINUS,"Decrease"),(1,icons::PLUS,"Increase")] {
        let id=if zoom {if direction<0 {"zoom-out"} else {"zoom-in"}} else if direction<0 {"practice-down"} else {"practice-up"};
        let button=el().key(id).label(format!("{title} {label}")).role("button").focusable(true).size(36.0,36.0).center()
            .fill(elevated()).hover_fill(hover()).child(icons::glyph(path,14.0,soft()));
        spin=spin.child(el().w(1.0).h_full().fill(line_strong())).child(settings_controls::repeat(button,!zoom,move |s,n| {
            write(s,zoom,value(s,zoom)+direction*step*n);
        }));
    }
    spin
}

fn appearance(s:&UiState,system_still:bool,scale:f32) -> El {
    let mut swatches=row().w_full().gap(10.0).pt(12.0).pb(21.0);
    for grain in [Grain::Off,Grain::Fine,Grain::Medium,Grain::Strong] {
        let selected=s.prefs.grain==grain;
        let mut label=row().w_full().h(36.0).items_center().px(11.0).justify_between()
            .child(text(format!("{grain:?}")).font(BODY_MED).color(if selected {accent()} else {soft()}));
        if selected {label=label.child(icons::glyph(icons::CHECK,18.0,accent()));}
        swatches=swatches.child(col().key(format!("grain-{grain:?}")).role("radio").label(format!("{grain:?}")).checked(selected).focusable(true).press_on_return()
            .w(0.0).grow(1.0).radius(9.0).fill(if selected {c("#282b34")} else {c("#1b222d")})
            .border(1.0,if selected {accent()} else {c("#394150")}).clip_rounded(9.0).padding(1.0)
            .hover_border(if selected {accent()} else {c("#596779")})
            .child(super::motion::fade(texture(el().w_full().h(50.0).fill(c("#353d4c")),grain,275.0)
                .key(if selected {"selected-grain"} else {"sample-grain"}),0.54,0.57,0.0)).child(label)
            .on_press(move |s:&mut UiState|s.prefs.grain=grain));
    }
    let zoom=prefs::number(&s.preview.zoom,75,175);
    let hint=if zoom.is_none() {"Enter a whole number from 75 to 175.".into()}
        else if scale+0.001<s.zoom {format!("Fitted to {:.0}% in this window. A larger window will use {:.0}%.",scale*100.0,s.zoom*100.0)}
        else {"Resize the workspace. This dialog stays at its current size.".into()};
    let mut sizes=row().w_full().gap(7.0).pb(14.0);
    for n in [80,90,100,110,125,150] {
        let active=zoom==Some(n);
        sizes=sizes.child(action(format!("zoom-{n}"),format!("{n}%")).w(0.0).grow(1.0).h(33.0).center().radius(7.0)
            .fill(if active {c("#282b34")} else {c("#212733")}).border(1.0,if active {accent()} else {line_strong()})
            .child(text(format!("{n}%")).font(BODY_MED).color(if active {accent()} else {soft()}))
            .on_press(move |s:&mut UiState|write(s,true,n)));
    }
    let orders=&[("A-Z","A-Z"),("Z-A","Z-A"),("Modded first","Modded first"),("Native","Native")];
    let current=match s.prefs.order {Sort::Ascending=>"A-Z",Sort::Descending=>"Z-A",Sort::Modded=>"Modded first",Sort::Native=>"Native"};
    let order=select_field(s,"pref-sort","Library order",current,current.into(),orders,false,|s,v| {
        s.prefs.order=match v {"Z-A"=>Sort::Descending,"Modded first"=>Sort::Modded,"Native"=>Sort::Native,_=>Sort::Ascending};
    }).w(186.0).h(38.0);
    let still=switch("pref-still","Reduce motion",system_still || s.prefs.still,system_still,|s|s.prefs.still = !s.prefs.still);
    col().w_full().child(text("Surface grain").font(LABEL).color(ink()))
        .child(text("Choose a texture for the dark panels. The samples below are magnified.").font(BODY).color(muted()).pt(5.0).wrap().w_full())
        .child(swatches).child(block(s).child(field("Workspace zoom",&hint,spin(s,true))).child(sizes)
            .child(hairline(line_strong()).w_full())
            .child(field("Reduce motion",if system_still {"Your system requests reduced motion. Animations are off."} else {"Skip animations when switching games, opening menus and adjusting settings."},still))
            .child(hairline(line_strong()).w_full()).child(field("Library order","Choose how games are sorted in the sidebar.",order)))
}

fn controls(s:&UiState) -> El {
    let hints=switch("pref-hints","Show setting hints",s.prefs.hints,false,|s|s.prefs.hints = !s.prefs.hints);
    let current=format!("{:?}",s.prefs.drag);
    let speed=select_field(s,"pref-drag","Number dragging",&current,current.clone(),&[("Precise","Precise"),("Standard","Standard"),("Fast","Fast")],false,
        |s,v|s.prefs.drag=match v {"Precise"=>DragSpeed::Precise,"Fast"=>DragSpeed::Fast,_=>DragSpeed::Standard}).w(186.0).h(38.0);
    let mut keys=block(s);
    for (i,(label,chord)) in [("Larger steps","Shift + Up / Down"),("Find a setting","Ctrl + F"),("Apply game settings","Ctrl + S")].into_iter().enumerate() {
        if i!=0 {keys=keys.child(hairline(line_strong()).w_full());}
        keys=keys.child(row().w_full().items_center().justify_between().h(39.0).child(text(label).font(BODY).color(soft())).child(text(chord).font(BODY).color(muted())));
    }
    let hint=if prefs::number(&s.preview.practice,0,1000).is_some() {"Drag the value sideways, click to type or hold a button. This example does not change a game."} else {"Try a whole number from 0 to 1000."};
    col().w_full().child(block(s).child(field("Show setting hints","Explain each option below its name. The help buttons stay available either way.",hints))
        .child(hairline(line_strong()).w_full()).child(field("Number dragging","Precise takes more movement per step. Fast covers a larger range in one drag.",speed)))
        .child(el().h(17.0)).child(hairline(line_strong()).w_full()).child(el().h(4.0))
        .child(field("Try the number control",hint,spin(s,false))).child(keys)
}

pub(super) fn dialog(s:&UiState,scale:f32,height:f32,system_still:bool) -> El {
    let second=s.preview.controls;
    let pad=20.0;
    let mut tabs=row().w_full().h(46.0).px(pad).gap(27.0);
    for (controls,label,icon) in [(false,"Appearance",EYE),(true,"Controls",TUNE)] {
        let active=second==controls;
        tabs=tabs.child(widgets::tab(format!("prefs-{label}"),label,Some(icon),active)
            .on_press(move |s:&mut UiState| {
                prefs::preview(s);
                s.preview.zoom.replace_text(format!("{:.0}",s.zoom*100.0));
                s.preview.controls=controls;
            }));
    }
    let body=if second {controls(s)} else {appearance(s,system_still,scale)};
    let dialog=texture(col().key("preferences-dialog").w(630.0).scale(1.0/scale).radius(16.0).clip_rounded(16.0).fill(dock()).border(1.0,c("#394150")),s.prefs.grain,160.0)
        .modal_tx(true,prefs::cancel).on_escape(prefs::cancel).focus_return("preferences")
        .child(row().w_full().h(70.0).px(pad).gap(10.0).items_center().child(icons::glyph(GEAR,21.0,accent()))
            .child(text("App preferences").font(TextStyle::new(22.0,600.0).tracking(-0.65)).color(ink()).grow(1.0))
            .child(action("panel-close","Close").size(30.0,30.0).center().child(icons::glyph(icons::X,22.0,soft())).on_press(prefs::cancel)))
        .child(tabs).child(hairline(line_strong()).w_full())
        .child(super::motion::tab(col()).key(if second {"prefs-controls"} else {"prefs-appearance"}).w_full().max_h((height-225.0).max(120.0)).scroll(ScrollSpec{stick_bottom:false})
            .child(col().key("prefs-content").w_full().padding(pad).gap(17.0).child(body.key("prefs-body"))
                .child(row().w_full().gap(9.0).child(icons::glyph(icons::INFO,16.0,muted()))
                    .child(text("Preferences are saved on this computer. Game settings are applied separately for each game. Unsaved drafts last until you close the app.").font(BODY.lh(18.5)).color(muted()).wrap().grow(1.0).shrink()))))
        .child(hairline(line_strong()).w_full())
        .child(row().w_full().items_center().h(67.0).px(pad).gap(9.0).fill(raised())
            .child(widgets::minor("pref-reset","Reset defaults",icons::UNDO2,soft()).on_press(prefs::reset))
            .child(el().grow(1.0))
            .child(widgets::button("pref-cancel","Cancel",Secondary,false,false).size(76.0,38.0).on_press(prefs::cancel))
            .child(widgets::button("pref-apply","Apply",Primary,false,prefs::number(&s.preview.zoom,75,175).is_none()).size(71.0,38.0).on_press(prefs::apply)));
    super::motion::modal(el().key("preferences-shade").pin(Some(0.0),Some(0.0),Some(0.0),Some(0.0)).center(),c("#030610").alpha(0.75),dialog)
}
