use rune::{col,el,hairline,row,text,Color,El,Key,PopupMenu,ScrollSpec,Tx};
use rune::tok::TextStyle;
use super::picker::{Picker,Trigger};
use crate::model::{GameEntry,GameSettings};
use super::fields::{self,Field};
use super::settings_view::{action,block,changed,files_button,notice,review};
use super::state::UiState;
use super::theme::{accent,c,danger,dock,ink,muted,soft,success,BODY,BODY_12,BODY_MED};
use super::widgets::{self,ButtonKind};
use super::{icons,settings_controls,wizard_state};
use wizard_state::{visible_steps,WizardStep};

pub(super) const COMPASS:&str="M10 10L5 22M14 10L19 22M12 4V2M15 7A3 3 0 1 1 9 7A3 3 0 1 1 15 7M3 13C4.99073 16.0242 8.27968 18 12 18C15.7203 18 19.0093 16.0242 21 13M12 17V19";

pub(super) fn navigation(s:&UiState,step:WizardStep,form:&GameSettings,width:f32,height:f32) -> El {
    let choices=visible_steps(form);
    if width==0.0 {
        let current=step.title();
        let face=action("section-jump",current).w(182.0).h(35.0).px(10.0).fill(c("#10141b"));
        let jump=super::picker::choice(face,text(current).font(BODY_MED).color(ink()).grow(1.0),current,super::picker::is_open(s,"section-jump"))
            .picker(move |s:&mut UiState,tx:&mut Tx| {
                let list=PopupMenu::picker(choices.iter().map(|s|(s.title(),s.title())),current);
                Picker::new(list,"section-jump",|s:&mut UiState,pick:Option<&str>,_:&mut Tx| {
                    let Some(form)=&s.settings.form else {return};
                    if let Some(step)=visible_steps(form).into_iter().find(|step|Some(step.title())==pick) {wizard_state::go(s,step);}
                }).show(s,tx);
            });
        return row().w_full().px(16.0).py(11.0).fill(dock()).child(jump).child(el().grow(1.0));
    }
    let mut list=col().key("guide-steps").grow(1.0).min_h(0.0).w_full().gap(3.0).scroll(ScrollSpec{stick_bottom:false});
    for (index,item) in choices.into_iter().enumerate() {
        let selected=item==step;
        if item==WizardStep::Menu {list=list.child(el().key("guide-gap").h(11.0));}
        list=list.child(action(format!("step-{item:?}"),item.title()).role("tab").focus_selected(selected)
            .w_full().h((height*0.049).clamp(37.0,46.0)).gap(11.0).px(11.0)
            .fill(if selected {c("#29313e")} else {Color::TRANSPARENT})
            .child(text(format!("{:02}",index+1)).font(BODY_MED).color(if selected {accent()} else {muted()}).w(20.0))
            .child(text(item.title()).font(TextStyle::new(13.5,485.0)).color(if selected {ink()} else {soft()}))
            .on_press(move |s:&mut UiState|wizard_state::go(s,item))
            .on_key(move |s:&mut UiState,e,tx| {
                let Some(form)=&s.settings.form else {return false};
                let steps=visible_steps(form);
                let i=match e.key {Key::Home=>0,Key::End=>steps.len()-1,Key::Up=>index.saturating_sub(1),Key::Down=>index+1,_=>return false};
                if let Some(&next)=steps.get(i) {wizard_state::go(s,next);tx.focus(format!("step-{next:?}"),false);}
                true
            }));
    }
    col().key("settings-index").w(width).h_full().min_h(0.0).px(13.0).pt((height*0.024).clamp(14.0,25.0)).pb(10.0).gap(16.0).fill(dock())
        .child(list).child(files_button())
}

pub(super) fn sheet(s:&UiState,game:&GameEntry,form:&GameSettings,width:f32,step:WizardStep) -> El {
    let steps=visible_steps(form);
    let mut progress=row().key("setup-progress").w_full().gap(6.0);
    let mut active=true;
    for item in &steps {
        let segment=el().key(format!("progress-{item:?}")).h(4.0).grow(1.0).radius(2.0);
        progress=progress.child(if *item==step {
            super::motion::fade(super::motion::level(segment,"active-step",accent(),c("#ffd1a6"),0.67,2.0),0.2,0.67,0.0)
        } else {segment.fill(if active {accent()} else {c("#2b333e")})});
        if *item==step {active=false;}
    }
    let (question,intro)=step.copy();
    let mut body=col().w_full().gap(16.0).child(progress)
        .child(col().w_full().gap(8.0).pt(4.0)
            .child(text(question).font(TextStyle::new(if width<530.0 {18.0} else {22.0},590.0).tracking(-0.6)).color(ink()).wrap().w_full())
            .child(text(intro).font(TextStyle::new(14.0,450.0).lh(21.0)).color(soft()).wrap().w_full()));
    let tier=game.compat.nvidia_tier;
    body=match step {
        WizardStep::Mode=>body.child(notice("Recommended: start with Follow game. If the game has no frame generation menu, check Scene feed before choosing Fixed 2x.")),
        WizardStep::Multiplier|WizardStep::Target if tier>0=>body.child(notice(format!("NVIDIA lists up to {tier}x MFG. The in-game result also depends on the GPU and driver."))),
        WizardStep::Multiplier|WizardStep::Target=>body.child(notice("The in-game result depends on the GPU and driver.")),
        WizardStep::Preset=>body.child(notice("Use Game / driver first. B may help a frozen image. C favors performance and requires DLSS-G 310.9.16 or newer.")),
        _=>body,
    };
    let ui=&s.settings;
    if let Some(error)=&ui.save_error {
        let id=game.id.clone();
        body=body.child(text(error).font(BODY).color(danger()).wrap().w_full())
            .child(widgets::button("reload-profile","Reload settings",ButtonKind::Secondary,false,ui.saving)
                .on_press(move |s:&mut UiState|super::settings_state::load_settings(s,&id)));
    }
    if step==WizardStep::Summary {
        let rows:Vec<Field>=fields::all().iter().copied().filter(|&f|changed(ui,f) || steps.iter().any(|st|st.shows(form,f))).collect();
        return body.child(review(ui,&rows));
    }
    let mut rows=block();
    for (index,field) in step.fields().filter(|&f|step.shows(form,f) || ui.editor.invalid.contains(f.key)).enumerate() {
        if index>0 {rows=rows.child(hairline(c("#2b333e")).w_full());}
        rows=rows.child(settings_controls::line_item(s,form,field,width-36.0,changed(ui,field),false));
    }
    body.child(rows)
}

pub(super) fn footer(s:&UiState,form:&GameSettings,step:WizardStep,width:f32,pad:f32) -> El {
    let ui=&s.settings;
    let steps=visible_steps(form);
    let index=steps.iter().position(|&st|st==step).unwrap_or_default();
    let invalid=fields::all().iter().find(|f|ui.editor.invalid.contains(f.key));
    let status=invalid.map_or_else(||format!("Step {} of {}",index+1,steps.len()),|f|format!("Check {}",f.label));
    let compact=width<570.0;
    let summary=step==WizardStep::Summary;
    let mut bar=row().key("settings-footer").w_full().items_center().gap(if compact {5.0} else {10.0}).h(if compact {55.0} else {59.0}).px(pad).fill(c("#131820"));
    if !compact || width>=480.0 {
        bar=bar.child(icons::glyph(if invalid.is_some() {icons::TRIANGLEALERT} else {COMPASS},16.0,if invalid.is_some() {danger()} else if ui.dirty() {accent()} else {success()}))
            .child(text(status).font(BODY_12).color(muted()).truncate().shrink());
    }
    let h=if compact {35.0} else {38.0};
    bar.child(el().grow(1.0))
        .child(widgets::button_with_icon("wizard-reset","Recommended",ButtonKind::Ghost,compact,ui.saving,(!compact).then(||icons::glyph(icons::UNDO2,15.0,muted()))).h(h).on_press(wizard_state::reset))
        .child(widgets::button("wizard-back",if index==0 {"Cancel"} else {"Previous"},ButtonKind::Secondary,compact,ui.saving).h(h).px(if compact {8.0} else {16.0})
            .on_press(|s:&mut UiState,tx:&mut Tx|wizard_state::advance(s,tx,false)))
        .child(widgets::button(if summary {"wizard-save"} else {"wizard-next"},if summary {"Apply settings"} else {"Continue"},ButtonKind::Primary,compact,ui.saving || invalid.is_some()).h(h).px(if compact {8.0} else {16.0})
            .on_press(|s:&mut UiState,tx:&mut Tx|wizard_state::advance(s,tx,true)))
}
