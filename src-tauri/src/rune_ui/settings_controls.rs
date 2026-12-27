use rune::{col,el,row,text,text_input,Align,Drag,El,Key,KeyEvent,Phase,Tx};
use rune::tok::TextStyle;
use crate::model::GameSettings;
use super::fields::{Control,Field,Section};
use super::settings_state::CaptureTarget;
use super::state::UiState;
use super::{icons,settings_view};
use super::theme::*;

pub(super) fn dynamic_feed(form:&GameSettings) -> bool {
    form.scene_feed_enabled && form.scene_feed_dlss && form.scene_feed_dlss_mode=="dynamic"
}

pub(super) fn hidden(f:&GameSettings,field:Field) -> bool {
    let dynamic=f.mode=="dynamic";
    match field.key {
        "multiplier"=>f.mode!="fixed",
        "dynamic-max"=>!dynamic,
        "lock-refresh"|"custom-fps"=>!dynamic && ((f.dlss_quality!=7 && !dynamic_feed(f)) || f.xemfg_standalone && f.xemfg_dynamic),
        "dlss-percent"=>f.dlss_quality!=6,
        "dlss-low"|"dlss-high"=>f.dlss_quality!=7 && !dynamic_feed(f),
        _=>false,
    }
}

fn locked(f:&GameSettings,field:Field) -> Option<&'static str> {
    if field.section==Section::Scene && field.key!="scene-enabled" && !f.scene_feed_enabled {return Some("Turn on Scene feed before adjusting this setting.");}
    if field.section==Section::Look && field.key!="dlss5-enable" && !f.dlss5 {return Some("Turn on DLSS 5 before adjusting this setting.");}
    match field.key {
        "custom-fps" if f.dynamic_lock_to_refresh_rate=>Some("Turn off the refresh rate lock to enter a target."),
        "reflex" if f.mode=="dynamic"=>Some("Dynamic mode controls the frame rate."),
        "scene-mode" if !f.scene_feed_dlss=>Some("Enable DLSS Super Resolution / DLAA to set scene feed quality."),
        "scene-opacity" if f.scene_feed_layer_view=="off"=>Some("Choose a layer above to adjust its visibility."),
        "scene-opacity" if f.scene_feed_layer_view=="grid"=>Some("The grid is always fully opaque."),
        "pinned-latency" if !f.latency_monitor=>Some("Enable the latency monitor to pin this row."),
        "dlss5-scale" if f.dlss5_resolution_scale_auto=>Some("Turn off Auto scale to choose a fixed size."),
        "from-cap" if !f.fps_unlock=>Some("Enable the FPS unlock to change the limit."),
        _=>None,
    }
}

fn hint(f:&GameSettings,field:Field) -> String {
    match field.key {
        "mode" if f.mode=="fixed"=>"Add the same number of extra frames each time.".into(),
        "mode" if f.mode=="dynamic"=>"Add more or fewer frames to reach a target speed.".into(),
        "multiplier" if f.multiplier==1=>"Only show frames drawn by the game.".into(),
        "multiplier"=>format!("At 60 FPS, {}x aims for {} displayed FPS.",f.multiplier,f.multiplier*60),
        "dlss-quality" if f.dlss_quality==7=>if f.xemfg_standalone && f.xemfg_dynamic {"Dynamic DLSS shares the FPS target with XeMFG."} else {"Dynamic DLSS shares the FPS target with Dynamic MFG, even with frame generation off."}.into(),
        "dlss-high" if f.dlss_dynamic_high>66 && matches!(f.dlss_sr_preset,12|13)=>format!("Preset {} can use much more video memory above 66%.",if f.dlss_sr_preset==12 {"L"} else {"M"}),
        "dlss-low"|"dlss-high"=>{
            let stop=match field.raw(f).as_str() {"33"=>"Ultra Performance. ","50"=>"Performance. ","58"=>"Balanced. ","66"=>"Quality. ","100"=>"DLAA. ",_=>""};
            format!("{stop}{}",field.hint)
        }
        "scene-mode" if dynamic_feed(f)=>"Dynamic uses the same resolution range and target as native Dynamic DLSS.".into(),
        "xemfg-frames" if f.xemfg_dynamic=>"Up to this multiplier. Choosing Off also turns off Dynamic XeMFG.".into(),
        "gpu-name" if f.gpu_name_override=>"The game will see an RTX 4090 instead of the actual adapter name.".into(),
        _=>field.hint.to_owned(),
    }
}

const HELP: &str = "M22 12A10 10 0 1 1 2 12A10 10 0 1 1 22 12 M9.5 9.5C9.5 8.11929 10.6193 7 12 7C13.3807 7 14.5 8.11929 14.5 9.5C14.5 10.3569 14.0689 11.1131 13.4117 11.5636C12.7283 12.0319 12 12.6716 12 13.5 M12.125 16.75H12M12.25 16.75C12.25 16.8881 12.1381 17 12 17C11.8619 17 11.75 16.8881 11.75 16.75C11.75 16.6119 11.8619 16.5 12 16.5C12.1381 16.5 12.25 16.6119 12.25 16.75Z";
pub(super) const DRAG: &str = "M5 9C4.39316 9.58984 2 11.1597 2 12C2 12.8403 4.39316 14.4102 5 15 M19 9C19.6068 9.58984 22 11.1597 22 12C22 12.8403 19.6068 14.4102 19 15 M2.42285 11.9795H21.868";

fn explanation(id: &str, field: Field) -> El {
    let help = super::field_help::get(id);
    let font = TextStyle::new(13.0,450.0).lh(20.0);
    let mut detail = col().key(format!("explanation-{id}")).w_full().gap(7.0).py(13.0).pl(17.0).pr(15.0)
        .fill(c("#11161e")).corners([2.0,8.0,8.0,2.0]).clip_rounded(8.0)
        .child(el().pin(Some(0.0),Some(0.0),None,Some(0.0)).w(2.0).fill(c("#6faccf")))
        .child(text(&help.meaning).font(font).color(c("#c0ccdc")).wrap().w_full())
        .child(text(&help.advice).font(font).color(ink()).wrap().w_full());
    if let Control::Number {step,unit,..} = field.control {
        let hint = if step < 1.0 || unit == "%" {
            "Drag the number sideways or click to type. Shift makes larger adjustments."
        } else {
            "Drag the number, click to type or hold a button to speed up. Shift changes the step to 10."
        };
        detail = detail.child(row().w_full().items_center().gap(8.0).child(icons::glyph(DRAG,16.0,accent_hover()))
            .child(text(hint).font(BODY.lh(18.0)).color(c("#aab8ca")).grow(1.0).shrink().wrap()));
    }
    detail
}

fn toggle(field:Field,form:&GameSettings,disabled:bool) -> El {
    let checked=matches!(field.raw(form).as_str(),"1"|"true");
    super::motion::switch(checked,false).key(format!("settings-{}-switch",field.key)).role("switch").label(field.label).checked(checked).focusable(!disabled)
        .press_on_return().disabled(disabled)
        .on_press(move |s:&mut UiState|s.settings.set(field,if checked {"false"} else {"true"}))
}

fn input(state:&UiState,field:Field,disabled:bool) -> El {
    let Some(buffer)=state.settings.editor.inputs.get(field.key) else {return el()};
    text_input(buffer,TextStyle::new(13.5,540.0)).key(format!("input-{}",field.key)).label(field.label)
        .align_y(Align::Center).h(33.0).grow(1.0).shrink().min_w(0.0).px(4.0).color(ink()).fill(rune::Color::TRANSPARENT)
        .border(0.0,rune::Color::TRANSPARENT).placeholder("Default",muted()).disabled(disabled)
        .on_edit_opt(move |s:&mut UiState|s.settings.editor.inputs.get_mut(field.key))
        .on_focus_change(move |s:&mut UiState,on,_|if !on {s.settings.sync_form_from_buffers();})
        .on_submit(|s:&mut UiState,_|{s.settings.sync_form_from_buffers();})
        .on_key(move |s:&mut UiState,e,tx|step_key(s,e,tx,field,false))
}

fn numeric_value(form:&GameSettings,field:Field) -> f32 {field.raw(form).parse().unwrap_or_default()}

fn set_number(s:&mut UiState,field:Field,n:f32,snap:bool) {
    let Control::Number{min,max,step,..}=field.control else {return};
    let mut value=((n/step).round()*step).clamp(min,max);
    if snap && matches!(field.key,"dlss-low"|"dlss-high") {
        if let Some(stop)=[33.0,50.0,58.0,66.0,100.0].into_iter().find(|stop| (value-stop).abs()<=2.0) {value=stop;}
    }
    if field.key=="dlss5-character" && value<0.0 {value=if value< -0.5 {-1.0} else {0.0};}
    if field.key=="from-cap" && value<30.0 {value=if value<15.0 {0.0} else {30.0};}
    let raw=if step==1.0 {format!("{value:.0}")} else {format!("{value:.2}")};
    s.settings.set(field,&raw);
}

fn bump(s:&mut UiState,field:Field,ticks:f32) {
    let Control::Number{step,..}=field.control else {return};
    s.settings.sync_form_from_buffers();
    let Some(f)=&s.settings.form else {return};
    let mut value=numeric_value(f,field)+ticks*step;
    if field.key=="from-cap" && value<30.0 {value=if ticks>0.0 {30.0} else {0.0};}
    if field.key=="dlss5-character" && value<0.0 {value=if ticks>0.0 {0.0} else {-1.0};}
    set_number(s,field,value,false);
}

fn step_key(s:&mut UiState,e:&KeyEvent,_:&mut Tx,field:Field,slider:bool) -> bool {
    let Control::Number{min,max,..}=field.control else {return false};
    let ticks=match e.key {
        Key::Up=>1.0, Key::Down=>-1.0, Key::PageUp=>10.0, Key::PageDown=>-10.0,
        Key::Right if slider=>1.0, Key::Left if slider=>-1.0,
        Key::Home if slider=>{set_number(s,field,min,false);return true;}
        Key::End if slider=>{set_number(s,field,max,false);return true;}
        _=>return false,
    };
    bump(s,field,if e.mods.shift {ticks*10.0} else {ticks});true
}

fn cancel_drag(s:&mut UiState,d:&mut Drag,field:Field) -> bool {
    let Some(form)=s.settings.form.as_ref() else {return true};
    if d.phase==Phase::Down {
        d.data=numeric_value(form,field);
        d.data_xy=[form.dlss_dynamic_low as f32,form.dlss_dynamic_high as f32];
    }
    if !d.cancelled() {return false;}
    if matches!(field.key,"dlss-low"|"dlss-high") {
        for &bound in super::fields::all() {
            match bound.key {
                "dlss-low"=>set_number(s,bound,d.data_xy[0],false),
                "dlss-high"=>set_number(s,bound,d.data_xy[1],false),
                _=>(),
            }
        }
    } else {set_number(s,field,d.data,false);}
    true
}

pub(super) fn repeat(button:El,large:bool,change:impl Fn(&mut UiState,i32)+Copy+'static) -> El {
    button.on_drag(move |s:&mut UiState,d:&mut Drag,tx:&mut Tx| {
        if d.phase!=Phase::Down && !tx.drag_repeat() {return;}
        let age=if d.phase==Phase::Down {0.0} else {d.data};
        let stride=if large && age>=3200.0 {5} else if large && age>=2100.0 {2} else {1};
        change(s,stride*if d.press_mods.shift {10} else {1});
        let wait=if age==0.0 {400.0} else {(155.0*(-(age-400.0)/820.0).exp()).max(32.0)};
        d.data=age+wait;
        tx.drag_repeat_after(std::time::Duration::from_secs_f32(wait/1000.0));
    }).on_key(move |s:&mut UiState,e,_| {
        if e.key==Key::Enter || matches!(&e.key,Key::Text(t) if t==" ") {
            change(s,if e.mods.shift {10} else {1});return true;
        }
        false
    })
}

fn number(state:&UiState,form:&GameSettings,field:Field,width:f32,disabled:bool) -> El {
    let Control::Number{min,max,step,unit}=field.control else {return el()};
    let slider=step<1.0 || unit=="%";
    let n=numeric_value(form,field);
    let rim=if state.settings.editor.invalid.contains(field.key) {danger()} else {line_strong()};
    let mut spin=row().w(if slider {92.0} else {width}).h(37.0).items_center().radius(7.0).clip_rounded(7.0).fill(c("#10141b")).border(1.0,rim)
        .child(el().key(format!("scrub-{}",field.key)).w(22.0).h(35.0).center().disabled(disabled).help("Drag left or right to adjust. Shift changes the step by 10.")
            .child(icons::glyph(DRAG,14.0,dim()))
            .on_drag(move |s:&mut UiState,d:&mut Drag,tx:&mut Tx| {
                if cancel_drag(s,d,field) {return;}
                if d.phase==Phase::Down {return;}
                let pixels=if max-min<=10.0 && step>=1.0 {18.0} else {3.0};
                let delta=(d.dx/(pixels*s.prefs.drag.factor())).trunc()*step*if tx.mods().shift {10.0} else {1.0};
                set_number(s,field,d.data+delta,false);
            }))
        .child(input(state,field,disabled));
    if !unit.is_empty() {spin=spin.child(text(unit).font(SMALL).color(muted()).pr(8.0));}
    if !slider {
        for (dir,path,word) in [(-1.0,icons::MINUS,"Decrease"),(1.0,icons::PLUS,"Increase")] {
            let button=el().key(format!("{word}-{}",field.key)).role("button").label(format!("{word} {}",field.label))
                .focusable(!disabled).disabled(disabled).size(34.0,35.0).center().fill(elevated()).hover_fill(hover()).child(icons::glyph(path,14.0,soft()));
            spin=spin.child(el().w(1.0).h_full().fill(line_strong())).child(repeat(button,max-min>500.0,move |s,n|bump(s,field,dir*n as f32)));
        }
        return spin;
    }
    let w=(width-116.0).max(38.0);
    let amount=w*((n-min)/(max-min)).clamp(0.0,1.0);
    let mut track=el().key(format!("slider-{}",field.key)).role("slider").label(format!("{}: {n}{unit}",field.label))
        .size(w,34.0).focusable(!disabled).disabled(disabled).control_click_presses().hover_group_pointer()
        .child(el().absolute(0.0,14.5).size(w,5.0).radius(2.5).fill(c("#414b59")))
        .child(super::motion::level(el().absolute(0.0,14.5).size(amount,5.0).frame_motion(rune::Anim::INSTANT),format!("fill-{n}"),accent(),c("#ffca99"),0.62,2.5))
        .child(el().absolute(amount-12.0,5.0).size(24.0,24.0).radius(12.0).frame_motion(rune::Anim::INSTANT).group_fill(accent().alpha(0.17)))
        .child(super::motion::level(el().absolute(amount-8.0,9.0).size(16.0,16.0).frame_motion(rune::Anim::INSTANT),format!("knob-{n}"),ink(),c("#ffd1ae"),0.56,8.0))
        .on_key(move |s:&mut UiState,e,tx|step_key(s,e,tx,field,true))
        .on_drag(move |s:&mut UiState,d:&mut Drag,tx:&mut Tx| {
            if d.press_mods.ctrl {tx.focus(format!("input-{}",field.key),false);return;}
            if !cancel_drag(s,d,field) {set_number(s,field,min+(max-min)*d.x/d.w.max(1.0),true);}
        });
    if matches!(field.key,"dlss-high"|"dlss-low") {
        for value in [33.0,50.0,58.0,66.0,100.0] {
            if value>=min {track=track.child(el().absolute(w*(value-min)/(max-min),25.0).size(1.0,4.0).fill(dim()));}
        }
    }
    row().w(width).items_center().gap(20.0).pl(4.0).child(track).child(spin)
}

fn control(state:&UiState,form:&GameSettings,field:Field,width:f32,disabled:bool) -> El {
    let key=format!("settings-{}",field.key);
    let raw=field.raw(form);
    match field.control {
        Control::Toggle=>toggle(field,form,disabled),
        Control::Strip(items)=>settings_view::segmented(state,&key,field.label,&raw,items,disabled,width<425.0,move |s,v|s.settings.set(field,v)),
        Control::Pick(items)=>{
            let custom=field.key=="scene-mip" && state.settings.editor.custom_mip;
            let display=if custom {"Custom".into()} else {field.display(form)};
            settings_view::select_field(state,&key,field.label,if custom {"custom"} else {&raw},display,items,disabled,move |s,v|s.settings.set(field,v)).w(width)
        }
        Control::Text=>row().w(width).h(35.0).px(6.0).radius(7.0).border(1.0,line_strong()).fill(bg()).child(input(state,field,disabled)),
        Control::Number{..}=>number(state,form,field,width,disabled),
        Control::Hotkey=>{
            let target=if field.key=="toggle-key" {CaptureTarget::ToggleKey} else {CaptureTarget::Keybind(field.key.into())};
            let key=if field.key=="toggle-key" {key} else {format!("keybind-{}",field.key)};
            settings_view::capture_control(key,raw,field.label.into(),state.settings.capture.as_ref()==Some(&target),target,disabled,move |s|super::settings_state::bind(s,field,"")).w(width)
        }
    }
}

pub(super) fn line_item(state:&UiState,form:&GameSettings,field:Field,width:f32,changed:bool,search:bool) -> El {
    let ui=&state.settings;
    let numeric_mip=field.key=="scene-mip" && matches!(field.control,Control::Number{..});
    let id=if numeric_mip {"mip-bias-value"} else {field.key};
    let invalid=ui.editor.invalid.contains(field.key) && (field.key!="scene-mip" || numeric_mip);
    let reason=if numeric_mip && !ui.editor.custom_mip {Some("Choose Custom in Texture mip bias to edit this.")}
    else if search && hidden(form,field) {Some(match field.key {
        "dlss-percent"=>"Choose Custom in DLSS quality to edit this.",
        "dlss-low"|"dlss-high"=>"Choose Dynamic in DLSS quality to edit this.",
        "multiplier"=>"Choose Fixed in Frame generation to edit this.",
        _=>"Choose Dynamic in Frame generation to edit this.",
    })} else {locked(form,field)};
    let disabled=ui.saving || (reason.is_some() && !invalid);
    let wide=matches!(field.control,Control::Strip(_));
    let stacked=wide || (width<438.0 && !matches!(field.control,Control::Toggle));
    let slider=matches!(field.control,Control::Number{step,unit,..} if step<1.0 || unit=="%");
    let control_width=if wide {width} else if stacked {width.min(360.0)} else if slider {(width*0.49).max(218.0)} else {(width*0.31).clamp(180.0,245.0)};
    let open = ui.editor.help == Some(id);
    let mut title=row().items_center().gap(4.0).child(text(field.label).font(TextStyle::new(14.0,530.0)).color(if disabled {c("#b1bbcb")} else {ink()}).wrap().shrink())
        .child(el().key(format!("help-{id}")).label(format!("Explain {}",field.label)).role("button").focusable(true).press_on_return()
            .size(24.0,24.0).center().radius(12.0).expanded(open).help("What does this do?")
            .fill(accent().alpha(if open {0.07} else {0.0})).hover_fill(accent().alpha(0.07)).hover_group_pointer()
            .child(icons::glyph(HELP,16.0,if open {accent_hover()} else {c("#97a6bc")}).group_color(accent_hover()))
            .on_press(move |s:&mut UiState, tx:&mut Tx| {
                s.settings.editor.help = (!open).then_some(id);
                if !open {tx.scroll_into_view(format!("row-{id}"));}
            }));
    if changed {title=title.child(el().size(6.0,6.0).radius(3.0).fill(accent()));}
    let help=reason.map_or_else(||hint(form,field),str::to_owned);
    let inline=wide && width>510.0 && matches!(field.key,"mode"|"multiplier");
    let mut copy=if inline {row().items_center().justify_between().gap(10.0)} else {col().gap(4.0)};
    copy=copy.child(title);
    if !help.is_empty() && (state.prefs.hints || reason.is_some()) {
        let caption=text(help).font(TextStyle::new(12.5,450.0).lh(18.5)).color(if disabled {dim()} else {c("#a7b2c3")}).wrap();
        copy=copy.child(if inline {caption.shrink()} else {caption.w_full()});
    }
    if invalid {
        let error=match field.control {
            Control::Number{..} if field.key=="from-cap"=>"Enter 0 or a whole number from 30 to 360.".into(),
            Control::Number{..} if field.key=="dlss5-character"=>"Enter -1 or a value from 0 to 2.".into(),
            Control::Number{min,max,..}=>format!("Enter a value from {min} to {max}."),
            _=>"Check the value above.".into(),
        };
        copy=copy.child(text(error).font(BODY_12).color(danger()));
    }
    let widget=control(state,form,field,control_width,disabled).opacity(if disabled {0.5} else {1.0});
    let content=if stacked {col().w_full().gap(9.0).child(copy.w_full()).child(widget)}
        else {row().w_full().gap(18.0).items_center().child(copy.grow(1.0).min_w(0.0).shrink()).child(widget)};
    let mut item=col().key(format!("row-{id}")).w_full().gap(10.0).py(12.0).child(content);
    if open {
        item=item.child(super::motion::fade(explanation(id,field),0.0,0.61,0.0)).pb(15.0);
    }
    item
}
