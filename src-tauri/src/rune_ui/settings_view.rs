use rune::{col, el, hairline, row, text, text_input, Align, Color, Cx, El, Key, PopupMenu, ScrollSpec, Tx};
use rune::tok::TextStyle;
use crate::model::{GameEntry, GameSettings};
use super::fields::{self, Field, Options, Section, SECTIONS};
use super::settings_state::{self, CaptureTarget, SettingsUi};
use super::state::{Panel, UiState};
use super::{icons, keys, settings_controls, widgets};
use super::widgets::{ButtonKind, Tone};
use super::theme::*;
use super::picker::{Picker,Trigger};

const NAME:TextStyle=TextStyle::new(14.5,550.0);
const HINT:TextStyle=TextStyle::new(12.5,450.0);
const NAV:TextStyle=TextStyle::new(13.5,485.0);
const HEADING:TextStyle=TextStyle::new(22.0,590.0);

fn title(section:Section) -> &'static str {
    SECTIONS.iter().find(|(id,_)|*id==section).map_or("Settings",|(_,label)|*label)
}

fn symbol(section:Section) -> &'static str {
    match section {
        Section::Frames=>icons::SPEED,
        Section::Quality|Section::Menu=>super::desk::MONITOR,
        Section::Models=>icons::PICTURE,
        Section::Scene=>icons::FILM,
        Section::Xe=>icons::GPU,
        Section::Look=>icons::EYE,
        Section::Keys=>icons::KEYBOARD,
        Section::Compatibility=>icons::WRENCH,
        Section::Diagnostics=>icons::PULSE,
        Section::Advanced=>super::dashboard::TUNE,
    }
}

pub(super) fn action(key:impl Into<String>,label:impl Into<String>) -> El {
    row().key(key.into()).label(label.into()).role("button").focusable(true).press_on_return()
        .items_center().gap(7.0).radius(7.0).hover_fill(hover())
}

pub(super) fn segmented<F>(state:&UiState,key:&str,label:&str,current:&str,options:Options,disabled:bool,small:bool,action:F) -> El
where F: Fn(&mut UiState,&str) + Copy + 'static {
    let mut strip=row().w_full().role("radiogroup").label(label.to_owned()).gap(3.0).radius(9.0)
        .padding(3.0).fill(c("#0e1219")).border(1.0,line_strong());
    let rate=key=="settings-multiplier";
    for &(value,caption) in options {
        let active=value==current;
        let weight=if caption=="Game / driver" {2.1} else if caption=="Off (1x)" {1.45} else {1.0};
        let face=el().key(format!("{key}-{value}")).role("radio").label(caption).checked(active)
            .focusable(!disabled).press_on_return().disabled(disabled).w(0.0).grow(weight).min_w(0.0)
            .h(if small {29.0} else if rate {36.0} else {34.0}).center().radius(6.0)
            .fill(if active {c("#303948")} else {Color::TRANSPARENT})
            .border(1.0,if rate && active {accent()} else {Color::TRANSPARENT})
            .hover_fill(if active {c("#303948")} else {hover()})
            .on_press(move |s:&mut UiState,tx:&mut rune::Tx| {
                action(s,value);
                if rate && !active {super::motion::flash(s,tx,value.parse().unwrap_or(1));}
            })
            .child(text(caption).font(if small {BUTTON_SMALL} else if rate {TextStyle::new(16.0,510.0)} else {TextStyle::new(14.0,510.0)})
                .color(if active && rate {accent()} else if active {ink()} else {soft()}).truncate().shrink());
        strip=strip.child(if rate && active {
            super::motion::marks(state,face,value.parse().unwrap_or(1),if small {3.0} else {4.0})
        } else {face});
    }
    strip.opacity(if disabled {0.45} else {1.0})
}

pub(super) fn select_field<F>(state:&UiState,key:&str,label:&str,current:&str,display:String,options:Options,disabled:bool,choose:F) -> El
where F: Fn(&mut UiState,&str)+Copy+'static {
    let picked=current.to_owned();
    let anchor=key.to_owned();
    let open=super::picker::is_open(state,key);
    let face=action(key,format!("{label}: {display}")).w_full().h(35.0).px(11.0)
        .fill(c("#10141b")).focusable(!disabled).disabled(disabled);
    super::picker::choice(face,text(display).font(TextStyle::new(13.0,480.0)).color(ink()).grow(1.0).shrink().truncate(),&format!("{key}-{current}"),open)
        .picker(move |s:&mut UiState,tx:&mut Tx| {
            let menu=PopupMenu::picker(options.iter().copied(),&picked);
            Picker::new(menu,&anchor,move |s:&mut UiState,value:Option<&str>,_:&mut Tx| {
                if let Some(value)=value {choose(s,value);}
            }).show(s,tx);
        })
}

pub(super) fn capture_control<F>(key:String,value:String,label:String,listening:bool,target:CaptureTarget,disabled:bool,clear:F) -> El
where F: Fn(&mut UiState)+Clone+'static {
    let menu=!matches!(target,CaptureTarget::Keybind(_));
    let shown=if listening {"Press a key...".into()} else if value.is_empty() {
        if menu {"Backspace".into()} else {"Unbound".into()}
    } else if menu {keys::vk_label(&value)} else {keys::combo_label(&value)};
    let mut group=row().w_full().items_center().gap(6.0).child(
        action(key.clone(),format!("{label}: {shown}")).grow(1.0).shrink().h(35.0).px(10.0).fill(bg())
            .border(1.0,if listening {accent()} else {line_strong()}).focusable(!disabled).disabled(disabled)
            .child(icons::glyph(icons::KEYROUND,14.0,muted()))
            .child(super::motion::fade(text(&shown).key(format!("binding-{shown}")).font(BODY_MED).color(if value.is_empty() {muted()} else {ink()}).truncate().shrink(),0.0,0.56,0.0))
            .on_press(move |s:&mut UiState|settings_state::begin_capture(s,target.clone())));
    if !value.is_empty() && !listening {
        group=group.child(action(format!("{key}-clear"),"Clear shortcut").size(31.0,31.0).center().disabled(disabled)
            .child(icons::glyph(icons::X,14.0,muted())).on_press(move |s:&mut UiState|clear(s)));
    }
    group
}

fn search(state:&UiState) -> El {
    let edit=&state.settings.editor.search;
    let mut bar=row().w_full().h(35.0).px(10.0).gap(8.0).items_center().radius(8.0).fill(elevated()).border(1.0,line_strong())
        .child(icons::glyph(icons::SEARCH,16.0,muted()))
        .child(text_input(edit,BODY).key("find-setting").label("Find a setting").placeholder("Find a setting",muted())
            .grow(1.0).shrink().min_w(0.0).align_y(Align::Center).h(32.0).color(ink()).fill(Color::TRANSPARENT)
            .border(0.0,Color::TRANSPARENT).px(0.0).on_edit(|s:&mut UiState| {
                s.settings.editor.help=None;
                &mut s.settings.editor.search
            }));
    if !edit.text.is_empty() {
        bar=bar.child(action("clear-setting","Clear search").size(16.0,20.0).child(icons::glyph(icons::X,13.0,muted()))
            .on_press(|s:&mut UiState| {s.settings.editor.help=None; s.settings.editor.search.replace_text("");}));
    }
    bar
}

fn navigate(s:&mut UiState,section:Section) {
    s.settings.sync_form_from_buffers();
    s.settings.editor.select(section);
}

pub(super) fn files_button() -> El {
    action("profile-files","Settings files").h(37.0).px(11.0).gap(11.0).child(icons::glyph(icons::FOLDEROPEN,17.0,muted()))
        .child(text("Settings files").font(BODY).color(muted()))
        .on_press(|s:&mut UiState|s.panel=Some(Panel::SettingsFiles))
}

fn navigation(state:&UiState,width:f32,height:f32,changes:&[Field]) -> El {
    let editor=&state.settings.editor;
    if width==0.0 {
        let current=title(editor.section);
        let face=action("section-jump",current).h(35.0).w(152.0).px(9.0).fill(elevated());
        let jump=super::picker::choice(face,text(current).font(BUTTON_SMALL).color(ink()).truncate().grow(1.0).shrink(),current,super::picker::is_open(state,"section-jump"))
            .picker(move |s:&mut UiState,tx:&mut Tx| {
                let options=PopupMenu::picker(SECTIONS.iter().map(|(_,name)|(*name,*name)),current);
                Picker::new(options,"section-jump",|s:&mut UiState,pick:Option<&str>,_:&mut Tx| {
                    if let Some((id,_))=SECTIONS.iter().find(|(_,name)|Some(*name)==pick) {navigate(s,*id);}
                }).show(s,tx);
            });
        return row().w_full().px(16.0).py(11.0).gap(9.0).fill(dock()).child(jump).child(el().grow(1.0).shrink().min_w(0.0).child(search(state)));
    }
    let mut tabs=col().w_full().gap(3.0);
    for (i,&(section,name)) in SECTIONS.iter().enumerate() {
        let active=editor.section==section && editor.search.text.is_empty() && !editor.review;
        let mut tab=action(format!("section-{section:?}"),name).w_full().h((height*0.049).clamp(37.0,46.0)).px(11.0).gap(11.0)
            .role("tab").focus_selected(active).fill(if active {c("#29313e")} else {Color::TRANSPARENT}).hover_group_pointer()
            .hover_fill(if active {c("#29313e")} else {hover()})
            .on_press(move |s:&mut UiState|navigate(s,section))
            .on_key(move |s:&mut UiState,e,tx| {
                let index=match e.key {Key::Up=>i.saturating_sub(1),Key::Down=>i+1,Key::Home=>0,Key::End=>SECTIONS.len()-1,_=>return false};
                if let Some(&(id,_))=SECTIONS.get(index) {
                    navigate(s,id); tx.focus(format!("section-{id:?}"),false);
                }
                true
            })
            .child(icons::glyph(symbol(section),18.0,if active {accent()} else {muted()}))
            .child(text(name).font(NAV).color(if active {ink()} else {c("#b4bece")} ).group_color(ink()).grow(1.0).shrink().truncate());
        if changes.iter().any(|f| f.section==section) || section==Section::Look && extended_look(&state.settings) {
            tab=tab.child(el().size(6.0,6.0).radius(3.0).fill(accent()));
        }
        if section==Section::Menu {tabs=tabs.child(el().h(11.0));}
        tabs=tabs.child(tab);
    }
    col().key("settings-index").w(width).h_full().min_h(0.0).px(13.0).pt((height*0.024).clamp(14.0,25.0)).pb(10.0).gap(16.0).fill(dock())
        .child(el().w_full().px(4.0).child(search(state)))
        .child(col().key("settings-sections").w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec{stick_bottom:false}).child(tabs))
        .child(files_button())
}

pub(super) fn notice(message:impl Into<String>) -> El {
    row().w_full().gap(10.0).items_start().child(icons::glyph(icons::INFO,17.0,second()))
        .child(text(message.into()).font(TextStyle::new(13.0,450.0).lh(19.0)).color(soft()).grow(1.0).shrink().wrap())
}

pub(super) fn block() -> El {
    col().w_full().px(17.0).fill(raised()).radius(12.0).border(1.0,c("#2b333e"))
}

fn extended_look(ui:&SettingsUi) -> bool {
    ui.form.as_ref().zip(ui.saved.as_ref()).is_some_and(|(form,saved)|form.dlss5_extra!=saved.dlss5_extra)
}

pub(super) fn changed(ui:&SettingsUi,field:Field) -> bool {
    ui.editor.invalid.contains(field.key) || ui.form.as_ref().zip(ui.saved.as_ref()).is_some_and(|(form,saved)|field.raw(form)!=field.raw(saved))
}

pub(super) fn review(ui:&SettingsUi,changes:&[Field]) -> El {
    let mut list=col().w_full().gap(12.0);
    let (Some(form),Some(saved))=(&ui.form,&ui.saved) else {return list};
    for &(section,name) in SECTIONS {
        let mut rows=block();
        let mut first=true;
        for &field in changes.iter().filter(|f|f.section==section) {
            if !first {rows=rows.child(hairline(line_strong()).w_full());}
            first=false;
            let invalid=ui.editor.invalid.contains(field.key);
            let value=if invalid {format!("Invalid: {}",ui.editor.inputs[field.key].text)} else {field.display(form)};
            let dirty=changed(ui,field);
            let mut values=col().shrink().items_end().gap(3.0)
                .child(text(value).font(BODY_MED).color(if invalid {danger()} else if dirty {accent()} else {soft()}).truncate().shrink());
            if dirty {values=values.child(text(format!("Was: {}",field.display(saved))).font(HINT).color(muted()).truncate().shrink());}
            rows=rows.child(action(format!("review-{}",field.key),field.label).w_full().px(10.0).py(12.0).justify_between()
                .child(text(field.label).font(NAME).color(ink()).wrap().grow(1.0).shrink())
                .child(values).child(icons::glyph(icons::RIGHT,16.0,muted()))
                .on_press(move |s:&mut UiState,tx:&mut Tx| {
                    if s.settings.editor.guide.is_some() {
                        if let Some(step)=s.settings.form.as_ref().and_then(|f|super::wizard_state::visible_steps(f).into_iter().find(|step|step.shows(f,field))) {
                            super::wizard_state::go(s,step);
                            tx.scroll_key_to(format!("row-{}",field.key),52.0);
                            return;
                        }
                        s.settings.editor.guide=None;
                    }
                    navigate(s,field.section);
                    if s.settings.form.as_ref().is_some_and(|f|settings_controls::hidden(f,field)) {
                        s.settings.editor.search.replace_text(field.label);
                    }
                    tx.scroll_key_to(format!("row-{}",field.key),52.0);
                }));
        }
        if section==Section::Look && extended_look(ui) {
            if !first {rows=rows.child(hairline(line_strong()).w_full());}
            first=false;
            rows=rows.child(action("review-look-extra","Additional look settings").w_full().px(10.0).py(12.0).justify_between()
                .child(text("Additional look settings").font(NAME).color(ink()))
                .child(text("Preset values").font(BODY_MED).color(accent()))
                .on_press(|s:&mut UiState|{s.settings.editor.guide=None;navigate(s,Section::Look);}));
        }
        if !first {list=list.child(text(name).font(NAME).color(soft())).child(rows);}
    }
    list
}

fn note_for(section:Section,game:&GameEntry) -> Option<String> {
    Some(match section {
        Section::Frames if game.compat.nvidia_tier>0=>format!("NVIDIA lists up to {}x MFG. The driver and GPU determine the applied multiplier.",game.compat.nvidia_tier),
        Section::Frames=>"The driver and GPU determine the applied multiplier.".into(),
        Section::Quality=>"For games with built-in DLSS. The game menu keeps its own setting. Some games need a restart.".into(),
        Section::Models=>"Super Resolution supports DirectX 11 and 12. Ray Reconstruction requires DirectX 12 without OptiScaler.".into(),
        Section::Scene=>"Vulkan and 2D games support frame generation only. On RTX, drivers before 621.24 need nvngx_dlssg.dll and nvngx_dlss.dll in RTXMFG-Streamline.".into(),
        Section::Xe=>"Experimental Intel frame generation. If you use NVIDIA frame generation and are happy with it, leave these settings alone.".into(),
        Section::Keys=>"Choose an action, then press a key or mouse button 4 or 5. Ctrl, Shift and Alt can be combined. Escape cancels.".into(),
        Section::Advanced=>"These are per-game INI overrides. Leave the defaults in place unless you are troubleshooting. Only use runtime folders you trust.".into(),
        _=>return None,
    })
}

fn sheet(state:&UiState,game:&GameEntry,form:&GameSettings,width:f32,changes:&[Field]) -> El {
    let ui=&state.settings;
    let editor=&ui.editor;
    let section=editor.section;
    let query=fields::normalize(&editor.search.text);
    let searching=!query.is_empty();
    let reviewing=editor.review && !searching;
    let heading=if searching {"Search results"} else if reviewing {"Review changes"} else {title(section)};
    let mut head=row().w_full().items_center().justify_between().gap(8.0)
        .child(text(heading).font(HEADING.tracking(-0.6)).color(ink()).shrink().wrap());
    if !reviewing {
        let caption=if searching {"Clear"} else {"Reset section"};
        head=head.child(action("reset-section",caption).h(34.0).px(8.0).child(icons::glyph(if searching {icons::X} else {icons::UNDO2},15.0,muted()))
            .child(text(caption).font(BODY).color(muted())).on_press(move |s:&mut UiState| {
                if searching {s.settings.editor.search.replace_text("");return;}
                let default=GameSettings::default();
                if section==Section::Look && !s.settings.saving {
                    if let Some(form)=&mut s.settings.form {form.dlss5_extra.clear();}
                }
                for &f in fields::all().iter().filter(|f|f.section==section) {s.settings.set(f,&f.raw(&default));}
            }));
    }
    let mut body=col().w_full().gap(16.0).child(head);
    if let Some(error)=&ui.save_error {
        let id=game.id.clone();
        body=body.child(widgets::callout(Tone::Danger,col().w_full().gap(8.0)
            .child(text(error).font(BODY).color(soft()).wrap().w_full())
            .child(widgets::button("reload-profile","Reload settings",ButtonKind::Secondary,false,ui.saving)
                .on_press(move |s:&mut UiState|settings_state::load_settings(s,&id)))));
    }
    for warning in &ui.warnings {body=body.child(widgets::callout(Tone::Warn,text(warning).font(BODY).color(soft()).wrap().w_full()));}
    if reviewing {return body.child(review(ui,changes));}
    if !searching {
        if let Some(message)=note_for(section,game) {body=body.child(notice(message));}
        if section==Section::Look && game.compat.has_dlss5 {
            let mut tabs=row().w_full().gap(8.0);
            for (presets,label) in [(false,"Controls"),(true,"Saved presets")] {
                tabs=tabs.child(widgets::button(if presets {"look-presets"} else {"look-controls"},label,
                    if editor.presets==presets {ButtonKind::Secondary} else {ButtonKind::Ghost},false,false)
                    .on_press(move |s:&mut UiState|s.settings.editor.presets=presets));
            }
            body=body.child(tabs);
            if editor.presets {return body.child(super::looks::list(state));}
        }
    }
    let mut groups:Vec<(Section,&str,Vec<Field>)>=Vec::new();
    let mut gated=false;
    for &field in fields::all() {
        if searching {
            if !field.matches(&query) {continue;}
        } else if field.section!=section {continue;}
        if field.section==Section::Look && !game.compat.has_dlss5 {gated=true;continue;}
        if !searching && settings_controls::hidden(form,field) && !editor.invalid.contains(field.key) {continue;}
        if !groups.last().is_some_and(|(id,name,_)|*id==field.section && *name==field.group) {
            groups.push((field.section,field.group,Vec::new()));
        }
        if let Some((_,_,rows))=groups.last_mut() {
            rows.push(field);
            if field.key=="scene-mip" && (editor.custom_mip || searching && field.mip_number().matches(&query)) {
                rows.push(field.mip_number());
            }
        }
    }
    if !searching && ((section==Section::Quality && form.dlss_quality==7) || (section==Section::Scene && settings_controls::dynamic_feed(form))) {
        if let Some((_,_,rows))=groups.first_mut() {
            if section==Section::Scene {rows.extend(fields::all().iter().copied().filter(|f|matches!(f.key,"dlss-low"|"dlss-high")));}
            rows.extend(fields::all().iter().copied().filter(|f|if form.xemfg_standalone && form.xemfg_dynamic {f.key=="xemfg-target"} else {matches!(f.key,"lock-refresh"|"custom-fps")}));
        }
    }
    if groups.is_empty() && !gated {body=body.child(notice("No settings found. Try a name like jitter or a feature like XeMFG."));}
    for (id,name,items) in groups {
        let mut rows=block();
        for (i,field) in items.into_iter().enumerate() {
            if i>0 {rows=rows.child(hairline(c("#2b333e")).w_full());}
            rows=rows.child(settings_controls::line_item(state,form,field,width-36.0,changed(ui,field),searching));
        }
        let caption=if searching && name.is_empty() {title(id).into()} else if searching {format!("{} / {name}",title(id))}
            else if id==Section::Models {String::new()} else {name.to_owned()};
        let mut group=col().key(format!("group-{id:?}-{name}")).w_full().gap(9.0);
        if !caption.is_empty() {group=group.child(text(caption).font(NAME).color(soft()));}
        body=body.child(group.child(super::preferences_view::texture(rows,state.prefs.grain,160.0)));
    }
    if gated {body=body.child(notice("DLSS 5 needs nvngx_dlssnr.dll beside the game executable. Rescan after adding the provider."));}
    body
}

fn footer(state:&UiState,width:f32,changes:&[Field],pad:f32) -> El {
    let ui=&state.settings;
    let dirty=ui.dirty();
    let count=changes.len()+usize::from(extended_look(ui));
    let invalid=fields::all().iter().find(|f|ui.editor.invalid.contains(f.key));
    let status=if let Some(f)=invalid {format!("Check {}",f.label)} else if ui.saving {"Saving settings...".into()}
        else if !dirty {"No pending changes".into()} else if count==1 {"1 unsaved change".into()} else {format!("{count} unsaved changes")};
    let compact=width<570.0;
    let mut bar=row().key("settings-footer").w_full().items_center().gap(if compact {5.0} else {10.0}).h(if compact {55.0} else {64.0}).px(pad).fill(c("#131820"));
    if !compact || !dirty {
        let tint=if invalid.is_some() {danger()} else if dirty {accent()} else {success()};
        bar=bar.child(icons::glyph(if dirty {icons::INFO} else {icons::CIRCLECHECK},16.0,tint))
            .child(super::motion::fade(text(&status).key(format!("status-{status}")).font(BODY_12).color(muted()).shrink().truncate(),0.62,0.57,0.0).enter_in_instant());
    }
    bar=bar.child(el().grow(1.0));
    if dirty || ui.editor.review {
        bar=bar.child(super::motion::fade(widgets::button("settings-revert","Revert",ButtonKind::Ghost,compact,ui.saving),0.0,0.59,0.0).enter_delay(0.035).enter_in_instant()
            .on_press(|s:&mut UiState| {settings_state::revert_settings(s);s.settings.editor.review=false;}))
            .child(super::motion::fade(widgets::button("settings-review",if ui.editor.review {"Back to settings"} else {"Review changes"},ButtonKind::Secondary,compact,ui.saving),0.0,0.61,0.0).enter_in_instant()
                .on_press(|s:&mut UiState| {let editor=&mut s.settings.editor;editor.review=!editor.review;editor.search.replace_text("");}));
    } else if !ui.warnings.is_empty() || ui.save_error.is_some() {
        bar=bar.child(widgets::button("settings-dismiss","Dismiss",ButtonKind::Ghost,compact,false).on_press(settings_state::dismiss_settings));
    }
    bar.child(widgets::button("settings-save","Apply settings",ButtonKind::Primary,compact,!dirty || ui.saving || invalid.is_some())
        .h(38.0).px(if compact {9.0} else {16.0}).help("Apply settings (Ctrl S)").on_press(settings_state::save_settings))
}

pub(super) fn view(state:&UiState,cx:&mut Cx<UiState>,width:f32,game:&GameEntry) -> El {
    let (_,height)=cx.window_size();
    let base=col().key("settings-view").w_full().grow(1.0).min_h(0.0).child(hairline(line()).w_full());
    let ui=&state.settings;
    let Some(form)=ui.form.as_ref() else {
        let id=game.id.clone();
        return base.child(col().w_full().padding(24.0).gap(16.0).child(notice(ui.error.clone().unwrap_or_else(||"Reading settings...".into())))
            .child(widgets::button("settings-retry","Try again",ButtonKind::Secondary,false,ui.loading).on_press(move |s:&mut UiState|settings_state::load_settings(s,&id))));
    };
    let nav=if width<=850.0 {0.0} else {(width*0.22).clamp(211.0,248.0)};
    let pad=if width<=560.0 {16.0} else if nav==0.0 {22.0} else {(width*0.0325).clamp(22.0,48.0)};
    let area=width-nav-if nav>0.0 {1.0} else {0.0};
    let changes=fields::all().iter().copied().filter(|&f|changed(ui,f)).collect::<Vec<_>>();
    let guide=ui.editor.guide.as_ref().map(|g|g.step);
    let (mut menu,body,bar)=if let Some(step)=guide {
        (super::wizard_view::navigation(state,step,form,nav,height),super::wizard_view::sheet(state,game,form,area-2.0*pad,step),super::wizard_view::footer(state,form,step,area,pad))
    } else {
        (navigation(state,nav,height,&changes),sheet(state,game,form,area-2.0*pad,&changes),footer(state,area,&changes,pad))
    };
    if nav==0.0 && width>560.0 {
        menu=menu.px(pad).child(action("profile-files","Settings files").size(30.0,35.0).center()
            .child(icons::glyph(icons::FOLDEROPEN,18.0,muted())).on_press(|s:&mut UiState|s.panel=Some(Panel::SettingsFiles)));
    }
    let body=if ui.editor.search.text.is_empty() {super::motion::fields(body)} else {body};
    let scroll=col().key(format!("settings-scroll-{guide:?}-{:?}-{}-{}-{}",ui.editor.section,ui.editor.review,ui.editor.presets,!ui.editor.search.text.is_empty()))
        .w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec{stick_bottom:false})
        .child(col().w_full().px(pad).py(17.0).child(body));
    let content=col().key("settings-main").grow(1.0).min_w(0.0).min_h(0.0).w(area)
        .child(scroll).child(hairline(line()).w_full()).child(bar);
    let menu=super::preferences_view::texture(menu,state.prefs.grain,160.0);
    if nav==0.0 {base.child(menu).child(content)} else {
        base.child(row().w_full().grow(1.0).min_h(0.0).child(menu).child(el().w(1.0).h_full().fill(line())).child(content.h_full()))
    }
}
