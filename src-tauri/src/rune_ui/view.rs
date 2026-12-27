use rune::{
    Align, Cx, El, PointerPress, PopupItem, PopupMenu,
    ScrollSpec, Span, SurfaceFit, Tx, col, el, hairline, row, text, text_input,
};

use crate::model::{GameEntry, ProxyOption};
use super::format::{initials, library_label};
use super::dashboard;
use super::picker::{self,Picker,Trigger};
use super::diagnostics_view;
use super::bulk_state;
use super::bulk_view;
use super::icons;
use super::library;
use super::desk;
use super::state::{
    InstallDialogMode, LoadPhase, Panel, PendingIntent, RailFilter, Sort, ToastTone, UiState, WorkspaceTab,
};
use super::settings_state;
use super::settings_view;
use super::theme::*;
use super::widgets::{self, ButtonKind, Tone};

pub fn view(state: &UiState, cx: &mut Cx<UiState>) -> El {
    let scale=state.zoom.min(state.zoom_limit);
    cx.zoom(scale);
    let system_still=cx.system_reduced_motion();
    state.reveal.system_still.set(system_still);
    cx.reduced_motion(system_still || state.prefs.still);
    cx.default_transition(rune::Transition::none());
    let (width, height) = cx.window_size();
    let still=system_still || state.prefs.still;
    cx.help_look(rune::HelpLook::system(true).fill(c("#272e39")).ink(ink()).ring(1.0,c("#414a59"))
        .radius(6.0).padding(10.0,6.0).font(BODY_12.lh(17.0)).max_width(Some(320.0_f32.min(width*0.85)))
        .gap(7.0).margin(8.0).delay(0.47).fade(if still {0.0} else {0.54},if still {0.0} else {0.51},1.0));
    let compact = width < 700.0;
    let visible=state.visible_indices();
    let no_matches=visible.is_empty() && !state.games.is_empty();
    let hide_library = width <= 660.0 && state.tab == WorkspaceTab::Settings && state.selected_game().is_some() && !no_matches;
    let rail_w = if hide_library { 0.0 } else if compact { 190.0 } else if width <= 900.0 { 249.0 } else if width<=1080.0 {265.0} else { (width * 0.247).clamp(286.0,390.0).round()-1.0 };
    let short=width>900.0 && height<760.0;
    let top = if compact { 52.0 } else if short {53.0} else { (height * 0.076).clamp(58.0,70.0).round()-1.0 };
    let bottom=if short {31.0} else {(height*0.047).clamp(35.0,46.0).round()-1.0};
    let row_height=if short {40.0} else {(height*0.055).clamp(42.0,54.0).round()};
    cx.titlebar_height(top * scale);
    // Rune paints the window buttons after the modal backdrop.
    let shaded = state.panel.is_some() || state.tab == WorkspaceTab::Diagnostics
        || state.bulk.is_some() || state.app_update.is_some() || state.pending_intent.is_some()
        || state.install_dialog != InstallDialogMode::None;
    cx.caption_color(if shaded {c("#41454d")} else {ink()});

    let base = row()
        .key("base")
        .w_full()
        .h_full()
        .fill(bg())
        .child(
            col()
                .w_full()
                .h_full()
                .min_h(0.0)
                .child(super::preferences_view::texture(topbar(state,width,top,cx.chrome_insets().trailing),state.prefs.grain,160.0))
                .child(hairline(line()).w_full())
                .child(scan_status(state, width, compact))
                .child(
                    row()
                        .w_full()
                        .grow(1.0)
                        .min_h(0.0)
                        .child(if hide_library {el().key("rail-hidden").w(0.0)} else {super::preferences_view::texture(rail(state,rail_w,row_height,visible),state.prefs.grain,160.0)})
                        .child(el().w(if hide_library {0.0} else {1.0}).h_full().fill(line()))
                        .child(
                            col()
                                .grow(1.0)
                                .shrink()
                                .h_full()
                                .min_w(0.0)
                                .min_h(0.0)
                                .disabled(no_matches).opacity(if no_matches {0.45} else {1.0})
                                .child(super::preferences_view::texture(workspace(state,cx,rail_w,compact),state.prefs.grain,160.0)),
                        ),
                )
                .child(hairline(line()).w_full())
                .child(super::preferences_view::texture(footer(state,compact,bottom),state.prefs.grain,160.0)),
        );
    let menu_visible=state.picker.is_some();
    let mut root = col()
        .key("root")
        .hover_motion_within(super::motion::HOVER,super::motion::HOVER)
        .w_full()
        .h_full()
        .on_button(|s: &mut UiState, button, tx: &mut Tx| {
            settings_state::capture_button(s, button, tx)
        })
        .on_layout(move |s:&mut UiState,[_,_,w,h]| {
            if s.viewport.replace((w,h)).is_some_and(|size|size!=(w,h)) && menu_visible {s.picker=None;}
            s.zoom_limit=((w*scale).round()/320.0).min((h*scale).round()/450.0).clamp(1.0,1.75);
        })
        .child(base);
    if state.tab==WorkspaceTab::Diagnostics {
        if let Some(game)=state.selected_game() {
            root=root.child(diagnostics_view::dialog(state,game,width,height,top,cx.chrome_insets().trailing));
        }
    }
    if state.bulk.is_some() {
        root = root.child(bulk_view::dialog(state, (width - 32.0).max(280.0), height));
    } else if let Some(update)=&state.app_update {
        root=root.child(super::updates::offer(state,update,width,height));
    } else if state.install_dialog != InstallDialogMode::None {
        root = root.child(super::management::review(state, width, height));
    } else if state.panel==Some(Panel::Preferences) {
        root=root.child(super::preferences_view::dialog(state,scale,height*scale,system_still));
    } else if let Some(panel) = state.panel {
        root = root.child(app_panel(state, panel, width, height, top, cx.chrome_insets().trailing));
    }
    if state.pending_intent.is_some() {
        root = root.child(pending_dialog(state, height));
    }
    if state.settings.capture.is_some() {
        root = root.child(capture_overlay(&state.settings.capture_note));
    }
    root = toasts_overlay(root,state,width,top+1.0);
    if let Some(menu)=&state.picker {root=picker::overlay(root,menu,cx);}
    if system_still || state.prefs.still {
        root.instant_changes().hover_motion_within(rune::Anim::INSTANT,rune::Anim::INSTANT)
    } else {super::motion::controls(root,state.light.as_ref())}
}

pub(super) fn progress_bar(key: &str, width: f32, fraction: f32) -> El {
    let width = width.max(1.0);
    let filled = (width * fraction.clamp(0.0, 1.0)).max(if fraction > 0.0 { 2.0 } else { 0.0 });
    row()
        .key(key)
        .w(width)
        .h(4.0)
        .radius(2.0)
        .clip_rounded(2.0)
        .fill(line_strong().alpha(0.65))
        .child(
            super::motion::level(el().key(format!("{key}-fill")).w(filled).h(4.0).frame_motion(rune::Anim::INSTANT),
                format!("step-{}",filled.round()),accent(),c("#ffd1a6"),0.54,2.0),
        )
}

fn scan_status(state: &UiState, width: f32, compact: bool) -> El {
    if !state.scanning || state.panel==Some(Panel::Refreshing) {
        return el().key("scan-status").w_full().h(0.0);
    }
    let progress = state.scan_progress.as_ref();
    let phase = progress
        .map(|value| value.stage.clone())
        .unwrap_or_else(|| "Checking library".to_string());
    let fraction = progress.map(|value| value.fraction()).unwrap_or(0.0);
    let count = progress
        .filter(|value| value.total > 0)
        .map(|value| format!("{} / {}", value.done, value.total))
        .unwrap_or_default();
    let pad = if compact { 10.0 } else { 16.0 };
    let mut info = row().w_full().items_center().gap(8.0)
        .child(icons::glyph(icons::REFRESHCW, 12.0, accent()))
        .child(text(phase.clone()).font(BODY_12).color(ink()).grow(1.0).shrink().truncate());
    if !count.is_empty() {
        info = info.child(text(count).font(MONO_SMALL).color(muted()));
    }
    col()
        .key("scan-status")
        .role("status")
        .label(format!("Scanning library: {phase}"))
        .w_full()
        .h(42.0)
        .justify_center()
        .gap(5.0)
        .px(pad)
        .fill(elevated().alpha(0.55))
        .child(info)
        .child(progress_bar("scan-progress", (width - pad * 2.0).max(1.0), fraction))
}

fn toasts_overlay(mut root:El,state:&UiState,width:f32,top:f32) -> El {
    if state.toasts.is_empty() {return root;}
    let mut prior=col().key("prior-notices").pin(None,None,Some(14.0),Some(100.0))
        .max_w((width-28.0).min(360.0)).items_end().gap(6.0).inert();
    for toast in state.toasts.iter().rev() {
        if toast.id!=state.toast_seq {
            prior=prior.child(row().key(format!("notice-{}",toast.id)).max_w((width-28.0).min(360.0))
                .px(14.0).py(10.0).fill(elevated()).border(1.0,line_strong()).radius(9.0)
                .child(text(&toast.message).font(BODY_12).color(soft()).wrap().shrink().max_lines(3)));
            continue;
        }
        let (icon, color, border) = match toast.tone {
            ToastTone::Ok => (icons::CIRCLECHECK, success(), c("#424e5c")),
            ToastTone::Warn => (icons::TRIANGLEALERT, warn(), line()),
            ToastTone::Error => (icons::CIRCLEALERT, danger(), danger().alpha(0.4)),
            ToastTone::Info => (icons::INFO, muted(), line()),
        };
        let id = toast.id;
        let notice=row()
                .key(format!("toast-{id}"))
                .role("status")
                .max_w((width-28.0).min(445.0))
                .min_h(45.0).items_center().gap(10.0)
                .pl(15.0).pr(8.0).py(6.0).radius(9.0)
                .fill(c("#242b36")).shadow(10.0,28.0,c("#05080e").alpha(0.78))
                .on_hover_change(move |s:&mut UiState,on:bool,tx:&mut Tx| {
                    if let Some(t)=s.toasts.iter_mut().find(|t|t.id==id) {
                        t.hovered=on;
                        if !on {
                            t.expires=std::time::SystemTime::now()+std::time::Duration::from_millis(3500);
                            tx.wake_at_wall_time(t.expires);
                        }
                    }
                })
                .border(1.0, border)
                .child(icons::glyph(icon,17.0,color))
                .child(
                    text(toast.message.clone())
                        .font(rune::tok::TextStyle::new(13.0,450.0).lh(18.0))
                        .color(ink())
                        .shrink().min_w(0.0)
                        .wrap().max_lines(3).help(toast.message.clone()),
                )
                .children(super::drafts::can_undo(state,id).then(|| {
                    widgets::minor("undo-settings","Undo",icons::UNDO2,accent_hover()).h(28.0).ml(6.0)
                        .on_press(move |s:&mut UiState,tx:&mut Tx|super::drafts::undo(s,tx,id))
                }))
                .child(
                    el().key(format!("toast-dismiss-{id}"))
                        .role("button")
                        .label("Dismiss")
                        .focusable(true)
                        .size(29.0,29.0).press_on_return()
                        .center()
                        .radius(6.0)
                        .hover_fill(line_strong())
                        .on_press(move |s: &mut UiState, _tx: &mut Tx| s.dismiss_toast(id))
                        .child(icons::glyph(icons::X,17.0,muted())),
                );
        let notice=if width<=660.0 {notice.pin(None,None,Some(14.0),Some(8.0))}
            else {notice.pin(None,Some(top+12.0),Some(14.0),None)};
        root=root.child(super::motion::fade(notice,0.0,0.60,0.51).enter_in_instant());
    }
    root.child(prior)
}

fn capture_overlay(note: &str) -> El {
    el()
        .key("key-capture-catcher")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .focusable(true)
        .autofocus()
        .fill(rune::Color::TRANSPARENT)
        .child(text(note).font(BODY_MED).color(ink()).px(12.0).py(8.0).radius(7.0).fill(elevated())
            .pin(Some(18.0),None,None,Some(12.0)))
        .on_press(|s: &mut UiState, _tx: &mut Tx| {
            settings_state::cancel_capture(s, "Capture cancelled by click.");
        })
        .on_focus_lost(|s: &mut UiState, _tx: &mut Tx| {
            settings_state::cancel_capture(s, "Capture cancelled by focus loss.");
        })
}

fn leave_pending(state: &mut UiState, tx: &mut Tx, discard:bool) {
    let Some(intent) = state.pending_intent.take() else { return };
    if state.settings.saving {return;}
    if discard && intent!=PendingIntent::Quick {
        state.settings.editor.guide=None;
        settings_state::revert_settings(state);
    }
    match intent {
        PendingIntent::Back=>super::drafts::overview(state,tx),
        PendingIntent::Quick=>super::drafts::replace(state,tx),
        PendingIntent::Select(id) => library::choose(state,&id),
        PendingIntent::Add => super::discovery::open(state),
        PendingIntent::Rescan => super::state::start_refresh(state),
    }
}

fn pending_dialog(state: &UiState, height: f32) -> El {
    let Some(pending) = &state.pending_intent else {
        return el().key("pending-dialog-missing");
    };
    let selected = state.selected_game();
    let selected_name = selected.map(|game| game.name.clone()).unwrap_or_else(|| "this game".to_string());
    let replace=matches!(pending,PendingIntent::Quick);
    let message = match pending {
        PendingIntent::Quick=>"This action would replace unsaved changes. Cancel to review them first.",
        PendingIntent::Back=>"Keep this draft for the next time you open game settings, or discard the changes. The current profile stays in use until you apply.",
        _=>"Keep edits in this session, or discard them before continuing. Drafts stay with their original folder and do not survive a restart.",
    };
    let focus_back = match pending {
        PendingIntent::Back=>"return".to_owned(),
        PendingIntent::Quick=>"tab-Settings".to_owned(),
        PendingIntent::Rescan => "refresh".to_string(),
        PendingIntent::Add => "add-game".to_string(),
        PendingIntent::Select(id) => format!("game-row-{id}"),
    };
    let mut subject=row().w_full().h(29.0).gap(10.0).items_center();
    if let Some(game)=selected.filter(|_|matches!(pending,PendingIntent::Back)) {
        subject=subject.child(art_box(state,game,29.0,29.0,11.0).key("pending-icon"));
    }
    let panel = col()
        .key("pending-dialog")
        .w(447.0)
        .radius(14.0)
        .clip_rounded(14.0)
        .fill(c("#191e26"))
        .border(1.0, line_strong())
        .modal_tx(true, |s: &mut UiState, _: &mut Tx| s.pending_intent = None)
        .on_escape(|s: &mut UiState, _: &mut Tx| s.pending_intent = None)
        .focus_return(focus_back)
        .child(
            row().w_full().h(76.0).px(20.0).items_center().justify_between()
                .child(
                    text(if matches!(pending,PendingIntent::Back) {"Leave game settings?"} else {"Unsaved settings"})
                        .font(rune::tok::TextStyle::new(20.0, 600.0).tracking(-0.4))
                        .color(ink()),
                )
                .child(
                    el().key("pending-close-x").role("button").label("Close")
                        .focusable(true).size(36.0, 36.0).center().radius(8.0).hover_fill(hover())
                        .on_press(|s: &mut UiState, _tx: &mut Tx| s.pending_intent = None)
                        .child(icons::glyph(icons::X, 21.0, muted())),
                ),
        )
        .child(
            col().w_full().px(20.0).pb(20.0).gap(15.0)
                .max_h((height - 180.0).max(80.0))
                .scroll(ScrollSpec { stick_bottom: false })
                .child(subject.child(text(selected_name).font(rune::tok::TextStyle::new(14.0,550.0)).color(ink()).truncate().shrink()))
                .child(text(message).font(rune::tok::TextStyle::new(13.5,450.0).lh(21.0)).color(soft()).wrap().w_full()),
        )
        .child(hairline(line()).w_full())
        .child(
            row().w_full().justify_end().items_center().gap(9.0).px(20.0).py(15.0)
                .child(if replace {el()} else {widgets::minor("pending-discard","Discard",icons::TRASH,muted()).h(35.0)
                    .on_press(|s: &mut UiState, tx: &mut Tx| leave_pending(s,tx,true))})
                .child(el().grow(1.0))
                .child(
                    widgets::button("pending-stay", "Cancel", ButtonKind::Secondary, false, false).size(76.0,38.0)
                        .on_press(|s: &mut UiState, _tx: &mut Tx| s.pending_intent = None),
                )
                .child(
                    if replace {widgets::button("pending-discard","Discard and continue",ButtonKind::Danger,false,false).h(38.0)
                        .on_press(|s:&mut UiState,tx:&mut Tx|leave_pending(s,tx,true))}
                    else {widgets::button("pending-keep",if matches!(pending,PendingIntent::Back) {"Keep draft"} else {"Keep drafts"},ButtonKind::Primary,false,false).min_w(100.0).h(38.0)
                        .on_press(|s:&mut UiState,tx:&mut Tx|leave_pending(s,tx,false))},
                ),
        );
    super::motion::modal(el().key("pending-backdrop")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .center(),bg().alpha(0.85),panel)
}

fn topbar(state: &UiState, width: f32, height: f32, trailing: f32) -> El {
    let compact = width <= 830.0 || width - trailing < 620.0;
    let action = |key: &str, title: &str, path: &str, disabled: bool| {
        let mut button = row().key(key.to_string()).role("button").label(title.to_string())
            .focusable(!disabled).press_on_return().disabled(disabled)
            .h(34.0).px(if compact { 7.0 } else if width<=1120.0 {8.0} else { 12.0 }).gap(8.0).center()
            .radius(7.0).hover_fill(hover()).child(icons::glyph(path,if key=="preferences" {19.0} else {17.0},soft()));
        if compact || key == "preferences" {
            button = button.help(title.to_string());
        } else {
            button = button.child(text(title.to_string()).font(rune::tok::TextStyle::new(13.0,500.0)).color(soft()));
        }
        if disabled { button.opacity(0.45) } else { button }
    };
    let mut brand = row().items_center().gap(12.0).child(app_mark());
    if width - trailing > 355.0 {
        brand = brand.child(text("MFG Unlocker").font(TOP_TITLE.tracking(-0.65)).color(ink()));
    }
    row().key("topbar").w_full().h(height).items_center().fill(chrome())
        .child(el().w(if compact { 12.0 } else if width<=1080.0 {18.0} else { 24.0 }).h_full().window_drag())
        .child(row().grow(1.0).h_full().items_center().window_drag().child(brand))
        .child(action("add-game", "Add game", icons::PLUS, state.adding)
            .on_press(|s: &mut UiState, tx: &mut Tx| choose_add_game(s, tx)))
        .child(action("refresh", "Rescan", icons::SYNC, state.refreshing || state.scanning || state.adding)
            .on_press(super::sources::open))
        .child(action("updates", "Updates", icons::UPDATE, false)
            .on_press(|s: &mut UiState| s.panel=Some(Panel::Updates)))
        .child(action("preferences", "Preferences", icons::GEAR,false)
            .on_press(super::prefs::open))
        .child(widgets::vline())
        .child(el().w(trailing+10.0))
}

fn app_panel(state: &UiState, panel: Panel, width: f32, height: f32, top: f32, trailing: f32) -> El {
    let origin;
    let (title, key) = match panel {
        Panel::ShortcutConflict(action) => {
            origin = if action == "toggle-key" {"settings-toggle-key".to_owned()} else {format!("keybind-{action}")};
            ("Key already in use", origin.as_str())
        }
        Panel::Launch => return super::management::launch(state,width,height),
        Panel::Discovery|Panel::ReviewLibrary|Panel::Refreshing|Panel::ScanResults=>return super::sources::view(state,panel,width,height),
        Panel::AddGame=>return super::discovery::add_panel(state,width,height),
        Panel::Preferences =>return super::preferences_view::dialog(state,state.zoom,height*state.zoom,false),
        Panel::Filters => ("Library filters","compat-filter"),
        Panel::Updates|Panel::Application|Panel::ReviewUpdates=>return super::updates::view(state,panel,width,height),
        Panel::Hardware => return hardware_details(state,width,height),
        Panel::Install|Panel::Executable|Panel::Files => return super::install_panel::view(state,panel,width,height,top,trailing),
        Panel::Compatibility|Panel::Components|Panel::Community|Panel::Reports=>return super::assessment::view(state,panel,width,height),
        Panel::SettingsFiles => ("Settings files", "profile-game"),
        Panel::Look(mode)=>(mode.title(),"look-presets"),
        Panel::Multiplier => ("How the multiplier works", "explain-rate"),
        Panel::CustomFps(true) => ("Custom target FPS", "target"),
        Panel::CustomFps(false) => ("Custom frame limit", "limit"),
    };
    let close = |s: &mut UiState, _: &mut Tx| {
        if s.panel==Some(Panel::SettingsFiles) {s.settings.import.cancel();}
        if s.picker.take().is_none() { s.panel=None; }
    };
    let mut actions = col().w_full().gap(14.0);
    if matches!(panel, Panel::ShortcutConflict(_)) {
        actions = actions.child(text(&state.settings.capture_note).font(BODY.lh(20.0)).color(soft()).wrap().w_full())
            .child(row().w_full().justify_end().child(widgets::button("shortcut-done","Done",ButtonKind::Primary,false,false).h(38.0).px(18.0).autofocus().on_press(close)));
    } else if let Panel::CustomFps(target)=panel {
        actions=dashboard::custom_fps(state,target);
    } else if let Panel::Look(mode)=panel {
        actions=super::looks::dialog(state,mode);
    } else if panel==Panel::Filters {
        actions=library::filters(state);
    } else if panel==Panel::SettingsFiles {
        actions=super::profile_files::view(state);
    } else if panel == Panel::Multiplier {
        actions=actions.child(text("At 3x, each frame drawn by the game gets two generated frames. A game rendering 60 FPS can display 180 FPS. Input still runs at the rendered rate.").font(BODY.lh(20.0)).color(soft()).wrap().w_full());
    }
    let wide=matches!(panel,Panel::Look(super::looks::Dialog::Mods));
    let dialog = col().key("app-panel").w((width-32.0).min(if wide {680.0} else {510.0})).radius(14.0).clip_rounded(14.0)
        .fill(raised()).border(1.0,line_strong()).modal_tx(true,close).on_escape(close).focus_return(key.to_owned())
        .child(row().w_full().px(20.0).h(70.0).items_center().justify_between()
            .child(text(title).font(TITLE).color(ink()))
            .child(el().key("panel-close").role("button").label("Close").size(30.0,30.0).center().radius(7.0)
                .focusable(true).press_on_return().hover_fill(hover()).on_press(close).child(icons::glyph(icons::X,17.0,soft()))))
        .child(hairline(line()).w_full())
        .child(actions.px(20.0).py(20.0).max_h((height-110.0).max(80.0)).scroll(ScrollSpec{stick_bottom:false}));
    let dialog=super::preferences_view::texture(dialog,state.prefs.grain,160.0);
    super::motion::modal(el().key("app-shade").pin(Some(0.0),Some(0.0),Some(0.0),Some(0.0)).center(),c("#030610").alpha(0.73),dialog)
}

fn app_mark() -> El {
    rune::canvas(rune::Shape::new().view_box(40.0,27.0).fill_svg(
        "M0 25 11.6 2h7.7l-4.1 8.3L23.7 2h6.9l-3.5 9.1L35 2h5L30 25h-7.5l4.6-10.3L16.8 25h-4.1l4.5-10.3L7.5 25Z",accent()
    )).key("app-mark").size(38.0,26.0)
}

pub(super) fn zoom_menu(zoom: f32) -> PopupMenu {
    let presets: [f32; 6] = [0.8, 0.9, 1.0, 1.1, 1.25, 1.5];
    let mut menu = PopupMenu::new();
    for value in presets {
        let percent = (value * 100.0).round() as u32;
        menu = menu.item(
            PopupItem::new(percent.to_string(), format!("{percent}%"))
                .checked((zoom - value).abs() < 0.001),
        );
    }
    menu.separator().item(PopupItem::new("reset", "Reset to 100%"))
}

pub(super) fn choose_add_game(state: &mut UiState, _: &mut Tx) {
    if state.settings.saving {return;}
    state.settings.sync_form_from_buffers();
    if state.settings.dirty() {
        state.pending_intent = Some(PendingIntent::Add);
    } else {
        super::discovery::open(state);
    }
}

fn library_tools(state: &UiState, narrow: bool,count:usize) -> El {
    let tool = |key: &str, title: &str, path: &str, active: bool| {
        el().key(key.to_string()).role("button").label(title.to_string()).help(title.to_string())
            .focusable(true).press_on_return().size(27.0,29.0).center().radius(6.0).hover_fill(hover())
            .child(icons::glyph(path,17.0,if active {accent()} else {muted()}))
    };
    let orders = [(Sort::Ascending,"A-Z"), (Sort::Descending,"Z-A"), (Sort::Modded,"Modded first"), (Sort::Native,"Native")];
    let order = orders.iter().find(|(id,_)| *id==state.order).unwrap().1;
    let mut sort = row().key("order").role("button").label(format!("Sort: {order}"))
        .help(format!("Sort: {order}")).h(29.0).px(4.0).items_center().gap(5.0).focusable(true)
        .press_on_return().radius(6.0).hover_fill(hover())
        .child(icons::glyph(icons::SORT,16.0,muted()))
        .picker(move |s:&mut UiState,tx:&mut Tx| {
            let mut menu=PopupMenu::new();
            for (id,title) in orders { menu=menu.item(PopupItem::new(title,title).checked(s.order==id)); }
            Picker::new(menu,"order",move |s:&mut UiState,pick:Option<&str>,tx:&mut Tx| {
                if let Some((id,_))=orders.iter().find(|(_,name)| Some(*name)==pick) { s.order = *id;s.persist_preferences();library::refresh(s,tx); }
            }).show(s,tx);
        });
    if !narrow && order.len()<=3 {
        sort=sort.child(text(order).font(BODY_12).color(muted()));
    }
    row().w_full().items_center().gap(3.0)
        .child(text("Library").font(rune::tok::TextStyle::new(if narrow {17.0} else {21.0},600.0).tracking(-0.5)).color(ink()))
        .child(if narrow {el()} else {text(count.to_string()).key("library-count").font(BODY).color(muted()).pl(6.0)})
        .child(el().grow(1.0))
        .child(tool("mark-games","Select games",super::desk::CHECKLIST,state.marking)
            .on_press(|s:&mut UiState| if s.marking || s.selected_ids.len()>1 {s.clear_selection()} else {s.marking=true;s.selected_ids.clear()}))
        .child(tool("compat-filter","Library filters",dashboard::TUNE,state.compatibility!=RailFilter::All)
            .on_press(|s:&mut UiState|s.panel=Some(Panel::Filters)))
        .child(sort)
}

fn rail(state: &UiState, width: f32, row_height: f32,visible:Vec<usize>) -> El {
    let row_height=row_height+if state.filter==RailFilter::Issues {15.0} else {0.0};
    let narrow = width < 275.0;
    let inset=if narrow {14.0} else {(width*0.061).clamp(15.0,24.0).round()};
    let mut filters = row().key("rail-filters").w_full().items_center().justify_between();
    for (filter,name) in [(RailFilter::All,"All"),(RailFilter::Installed,"Modded"),(RailFilter::Clean,if width<220.0 {"Clean"} else {"Unmodded"}),(RailFilter::Issues,"Issues")] {
        filters=filters.child(filter_tab(filter,name,state,narrow));
    }
    let mut search = row()
        .w_full()
        .h(36.0)
        .gap(9.0)
        .items_center()
        .px(10.0)
        .radius(8.0)
        .fill(elevated())
        .border(1.0, line_strong())
        .child(icons::glyph(icons::SEARCH, 16.0, muted()))
        .child(
            text_input(&state.search, BODY)
                .key("rail-search")
                .label("Search games")
                .placeholder("Search games", muted())
                .color(ink())
                .align_y(Align::Center)
                .grow(1.0)
                .shrink()
                .h(28.0)
                .px(0.0)
                .fill(rune::Color::TRANSPARENT)
                .border(0.0, rune::Color::TRANSPARENT)
                .on_edit(|s: &mut UiState| &mut s.search),
        );
    if !state.search.text.is_empty() {
        search = search.child(
            el().key("clear-search")
                .role("button")
                .label("Clear search")
                .focusable(true)
                .size(18.0, 18.0)
                .center()
                .radius(3.0)
                .hover_fill(hover())
                .on_press(|s: &mut UiState,tx:&mut Tx| {s.search.replace_text("");library::refresh(s,tx);tx.focus("rail-search",false);})
                .child(icons::glyph(icons::X, 12.0, dim())),
        );
    } else if !narrow {
        search=search.child(text("Ctrl K").font(MICRO).color(muted()).px(5.0).py(2.0).radius(4.0).border(1.0,line_strong()).fill(dock()));
    }

    let mut rail_col = col()
        .key("rail")
        .w(width)
        .h_full()
        .min_h(0.0)
        .fill(dock())
        .child(
            col()
                .w_full()
                .gap(9.0)
                .px(inset)
                .pt(if narrow {15.0} else {19.0})
                .child(library_tools(state,width<245.0,visible.len()).mb(6.0))
                .child(search)
                .child(filters),
        )
        .child(hairline(line()).w_full());

    if state.compatibility!=RailFilter::All && !(narrow && state.marking) {
        let label=library::filter_name(state.compatibility);
        rail_col=rail_col.child(row().key("active-filter").role("button").label(format!("Clear filter: {label}"))
            .focusable(true).press_on_return().h(28.0).px(inset).items_center().gap(6.0)
            .child(text(label).font(BODY_12).color(accent())).child(icons::glyph(icons::X,14.0,accent()))
            .on_press(|s:&mut UiState,tx:&mut Tx|{s.compatibility=RailFilter::All;library::refresh(s,tx);}));
    }
    if state.marking || state.selected_ids.len() > 1 {
        let install_count = bulk_state::selected_install_ids(state).len();
        let uninstall_count = bulk_state::selected_uninstall_ids(state).len();
        let count_label = text(if state.selected_ids.is_empty() {"Select all".to_owned()} else {format!("{} selected",state.selected_ids.len())})
            .key("select-visible").role("button").focusable(true).press_on_return().font(BODY_12).color(soft())
            .help("Select all visible games (Ctrl+A)").on_press(library::select_all);
        let mut install_btn = widgets::button("rail-bulk-install", "Install", ButtonKind::Ghost, true, install_count == 0 || state.scanning)
            .on_press(|s: &mut UiState, _tx: &mut Tx| {
                let ids = bulk_state::selected_install_ids(s);
                bulk_state::begin_install(s, ids);
            });
        if install_count == 0 {install_btn=el().w(0.0);} else {install_btn=install_btn.help(format!("Install ({install_count})"));}
        let mut uninstall_btn = widgets::button("rail-bulk-uninstall", "Uninstall", ButtonKind::Ghost, true, uninstall_count == 0 || state.scanning)
            .on_press(|s: &mut UiState, _tx: &mut Tx| {
                let ids = bulk_state::selected_uninstall_ids(s);
                bulk_state::begin_uninstall(s, ids);
            });
        if uninstall_count == 0 {uninstall_btn=el().w(0.0);} else {uninstall_btn=uninstall_btn.help(format!("Uninstall ({uninstall_count})"));}
        let clear_btn = el().key("clear-selection")
            .role("button")
            .label("Clear selection")
            .focusable(true)
            .size(24.0, 24.0)
            .center()
            .radius(4.0)
            .hover_fill(hover())
            .help("Clear selection")
            .on_press(|s: &mut UiState, _tx: &mut Tx| s.clear_selection())
            .child(icons::glyph(icons::X, 12.0, dim()));
        if width < 300.0 {
            rail_col = rail_col.child(
                col().w_full().gap(2.0).px(6.0).py(4.0).fill(elevated().alpha(0.6))
                    .child(
                        row().w_full().items_center().gap(4.0)
                            .child(count_label)
                            .child(el().grow(1.0))
                            .child(clear_btn),
                    )
                    .child(row().w_full().gap(4.0).items_center().child(install_btn).child(uninstall_btn)),
            );
        } else {
            rail_col = rail_col.child(
                row()
                    .w_full()
                    .items_center()
                    .gap(8.0)
                    .px(10.0)
                    .py(6.0)
                    .fill(elevated().alpha(0.6))
                    .child(count_label)
                    .child(el().grow(1.0))
                    .child(install_btn)
                    .child(uninstall_btn)
                    .child(clear_btn),
            );
        }
        rail_col = rail_col.child(hairline(line()).w_full());
    }

    let mut list = col().w_full();

    if let Some(scan) = &state.scan {
        if !scan.scan.errors.is_empty() {
            let mut warning_body = col().gap(3.0);
            warning_body = warning_body.child(
                text("Scan warnings").font(SMALL_MED).color(warn()),
            );
            for message in scan.scan.errors.iter().take(3) {
                warning_body = warning_body.child(text(message).font(SMALL).color(warn()).wrap());
            }
            if scan.scan.errors.len() > 3 {
                warning_body = warning_body.child(
                    text(format!("and {} more", scan.scan.errors.len() - 3))
                        .font(SMALL)
                        .color(muted()),
                );
            }
            list = list.child(
                el().w_full().px(8.0).py(8.0).child(widgets::callout(Tone::Warn, warning_body)),
            );
        }
        if scan.scan.steam_path.is_none() && !state.games.is_empty() {
            list = list.child(
                el().w_full().px(8.0).py(8.0).child(widgets::callout(
                    Tone::Info,
                    text("Steam was not found on this PC, so this list only has folders you added yourself.")
                        .font(SMALL)
                        .color(muted())
                        .wrap(),
                )),
            );
        }
    }

    if state.phase == LoadPhase::Loading && state.scan.is_none() {
        let mut skeleton = col().w_full().gap(4.0).px(12.0).py(12.0);
        for _ in 0..6 {
            skeleton = skeleton.child(
                row()
                    .w_full()
                    .gap(10.0)
                    .py(8.0)
                    .items_center()
                    .child(el().w(72.0).h(40.0).radius(3.0).fill(hover()))
                    .child(
                        col()
                            .grow(1.0)
                            .gap(6.0)
                            .child(el().w(154.0).h(10.0).radius(3.0).fill(hover()))
                            .child(el().w(102.0).h(8.0).radius(3.0).fill(hover())),
                    ),
            );
        }
        list = list.child(skeleton);
    } else if visible.is_empty() {
        let message = if state.games.is_empty() {
            "No games found yet."
        } else {
            if state.filter==RailFilter::Issues && state.search.text.is_empty() {"No modded games with issues"} else {"No matching games"}
        };
        let mut empty = col().w_full().items_center().gap(8.0).px(12.0).py(32.0).child(
            text(message).font(BODY_12).color(dim()),
        );
        if state.games.is_empty() {
            empty = empty.child(
                text("Add a game folder")
                    .font(BODY_12)
                    .color(muted())
                    .spans(vec![Span::new(0, "Add a game folder".len()).underline(line_strong())])
                    .role("button")
                    .focusable(true)
                    .on_press(|s: &mut UiState, tx: &mut Tx| choose_add_game(s, tx)),
            );
        } else {
            empty=empty.child(widgets::button("reset-library","Clear filters",ButtonKind::Secondary,false,false)
                .on_press(|s:&mut UiState,tx:&mut Tx| {
                    s.search.replace_text("");s.compatibility=RailFilter::All;s.filter=RailFilter::All;
                    library::refresh(s,tx);tx.focus("rail-search",false);
                }));
        }
        list = list.child(super::motion::fade(empty.key("empty-results"),0.0,0.64,0.0).enter_in_instant());
    } else {
        let order=std::rc::Rc::new(visible);
        let keys=order.clone();
        let rows=col().key(format!("games-{}",state.list_revision)).w_full()
            .virtual_rows_key_with(order.len(),row_height,
                move |s:&UiState,i,emit|emit(&format!("game-row-{}",s.games[keys[i]].id)),
                move |s:&UiState,i| {
                    let face=game_row(s,&s.games[order[i]],row_height,narrow).frame_motion(rune::Anim::INSTANT);
                    if s.list_intro.contains(&i) {
                        super::motion::library_row(face,i-s.list_intro.start,!s.last_search.is_empty())
                    } else {face}
                });
        list = list.child(col().w_full().px(8.0).py(if width<220.0 {3.0} else {7.0}).child(rows));
    }

    rail_col
        .child(
            col()
                .key("rail-scroll")
                .on_layout(move |s:&mut UiState,[_,_,_,height]|s.list_capacity=(height/row_height).ceil() as usize)
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec { stick_bottom: false })
                .child(list),
        )
        .child(hairline(line()).w_full())
        .child(row().w_full().h(43.0).items_center().px(inset).gap(7.0)
            .child(icons::glyph(icons::CIRCLECHECK,15.0,success()))
            .child(text(format!("{} modded",state.filter_count(RailFilter::Installed))).font(BODY_12).color(muted()))
            .child(el().grow(1.0))
            .child(text(format!("{} detected",state.games.len())).font(if narrow {MICRO} else {BODY_12}).color(muted())))
}

fn filter_tab(filter: RailFilter, title: &str, state: &UiState, narrow: bool) -> El {
    let active = state.filter == filter;
    let count = state.filter_count(filter);
    let mut b = row()
        .key(if filter==RailFilter::Clean {"filter-clean".to_owned()} else {format!("filter-{}",title.to_lowercase())})
        .role("button")
        .label(format!("{title}: {count} games"))
        .help(format!("{title}: {count} games"))
        .focusable(true)
        .press_on_return()
        .h(39.0).hover_group_pointer()
        .center()
        .gap(if narrow { 2.0 } else { 4.0 })
        .child(el().pin(Some(0.0),None,Some(0.0),Some(0.0)).h(2.0).fill(if active {accent()} else {rune::Color::TRANSPARENT}))
        .on_press(move |s: &mut UiState,tx:&mut Tx| {s.filter=filter;library::refresh(s,tx);})
        .child(text(title).font(if narrow { SMALL_11 } else { BODY_MED }).color(if active { ink() } else { muted() }).group_color(ink()));
    if filter==RailFilter::Issues && count>0 {
        b = b.child(
            text(count.to_string())
                .font(MONO_10)
                .color(warn()),
        );
    }
    b
}

fn game_row(state: &UiState, game: &GameEntry, height: f32,narrow:bool) -> El {
    let selected = state.selected_id.as_deref() == Some(game.id.as_str());
    let marking=state.marking || state.selected_ids.len()>1;
    let checked = marking && state.selected_ids.iter().any(|id| id == &game.id);
    let id = game.id.clone();
    let context_id = id.clone();
    let more_id=id.clone();
    let failure=state.sessions.failure(&id);
    let notes_badge = state.reports.get(game.app_id).is_some();

    let mut art = art_box(state, game, 26.0, 26.0, 11.0);
    if super::drafts::marked(&state.settings,game) {
        art=art.child(el().key(format!("draft-{}",game.id)).absolute(18.0,-2.0).size(10.0,10.0).radius(5.0).fill(accent()).border(2.0,dock()).help("Unsaved settings"));
    }
    let mut name=col().grow(1.0).shrink().min_w(0.0).gap(2.0)
        .child(text(&game.name).font(rune::tok::TextStyle::new(if narrow {13.0} else {13.5},450.0).tracking(-0.18))
            .color(if selected {ink()} else {soft()}).group_color(ink()).w_full().truncate());
    if let Some(reason)=failure.filter(|_|state.filter==RailFilter::Issues) {
        name=name.child(text(reason.title).font(SMALL).color(muted()).w_full().truncate());
    }
    let gap=if narrow {8.0} else {12.0};
    let mut name_line = row().grow(1.0).shrink().min_w(0.0).gap(gap).items_center().child(name);
    if notes_badge {
        name_line=name_line.child(icons::stroke(icons::FILE,14.0,1.8,second()).help("Community notes"));
    }
    if game.install.is_some() {
        let issue=failure.is_some();
        name_line=name_line.child(icons::stroke(if issue {icons::CIRCLEALERT} else {icons::CIRCLECHECK},16.0,1.8,if issue {warn()} else {success()}));
    } else {
        let (label,_,color)=super::assessment::assessment(game);
        if color!=muted() {name_line=name_line.child(el().size(6.0,6.0).radius(3.0).fill(color).help(label));}
    }

    let accent_bar = el()
        .pin(Some(0.0), Some(height*0.21), None, Some(height*0.21))
        .w(3.0)
        .radius(2.0)
        .fill(accent()).opacity(if selected {1.0} else {0.0}).opacity_motion(super::motion::HOVER);

    let bg=if checked {c("#2b303c")} else if selected {c("#272e39")} else {rune::Color::TRANSPARENT};
    let surface=el().key("row-surface").pin(Some(0.0),Some(2.0),Some(0.0),Some(2.0)).radius(7.0)
        .fill(bg).group_fill(if selected || checked {bg} else {elevated()}).group_press().press_fill(c("#323945"))
        .border(1.0,if checked {accent().alpha(0.48)} else {rune::Color::TRANSPARENT});
    let more=el().key(format!("more-{id}")).role("button").label("Game actions").help("Game actions (Shift+F10)")
        .size(26.0,28.0).ml(-7.0).mr(-6.0).radius(5.0).hover_fill(line_strong()).center().group_opacity(0.0,1.0)
        .child(icons::glyph("M6 12V12.5 M12 12V12.5 M18 12V12.5",19.0,soft()))
        .on_press(move |s:&mut UiState,tx:&mut Tx| {
            if let Some(p)=tx.press_point() {game_menu(s,tx,more_id.clone(),PointerPress{x:p.window_x,y:p.window_y});}
        });

    row()
        .key(format!("game-row-{}", game.id))
        .role("option")
        .label(game.name.clone())
        .focusable(true)
        .focus_selected(selected)
        .help(format!("{} / {}",game.name,library_label(game)))
        .help_side(rune::Side::Right)
        .w_full()
        .items_center()
        .gap(gap).hover_group().press_group()
        .h(height)
        .radius(7.0)
        .px(if narrow {9.0} else {12.0})
        .on_press(move |s: &mut UiState, tx: &mut Tx| s.select_with_mods(&id, tx.mods()))
        .on_secondary_press(move |s:&mut UiState,press:PointerPress,tx:&mut Tx|game_menu(s,tx,context_id.clone(),press))
        .child(surface).child(accent_bar)
        .children(marking.then(||el().size(18.0,18.0).radius(5.0).center()
            .fill(if checked {accent()} else {rune::Color::TRANSPARENT})
            .border(1.0,if checked {accent()} else {c("#627082")})
            .children(checked.then(||icons::stroke(icons::CHECK,15.0,2.0,accent_ink())))))
        .child(art).child(name_line).child(more)
}

fn game_menu(s:&mut UiState,tx:&mut Tx,id:String,press:PointerPress) {
            if s.settings.saving {return;}
            let batch=s.marking && s.selected_ids.contains(&id);
            library::choose(s,&id);
            if !batch {
                let Some(game)=s.selected_game() else {return};
                let installed=game.install.is_some();
                let mut menu=PopupMenu::new().item(PopupItem::new("title",game.name.clone()).enabled(false)).separator()
                    .item(PopupItem::new("manage",if installed {"Manage mod"} else {"Install mod"}))
                    .item(PopupItem::new("diagnostics","View diagnostics"))
                    .item(PopupItem::new("compatibility","Compatibility"))
                    .item(PopupItem::new("executable","Choose executable"))
                    .item(PopupItem::new("settings","Game settings"))
                    .item(PopupItem::new("files","Game files"));
                if game.exe_path.is_some() && !s.launching {menu=menu.item(PopupItem::new("launch","Launch game"));}
                if installed {menu=menu.separator().item(PopupItem::new("undo","Uninstall mod").destructive(true).enabled(!s.scanning && s.install_busy.is_none()));}
                menu=menu.item(PopupItem::new("mark","Select multiple"));
                picker::context(s,tx,menu,press,move |s:&mut UiState,pick:Option<&str>,_:&mut Tx| {
                    if s.selected_id.as_ref()!=Some(&id) {return;}
                    match pick {
                        Some("manage")=>s.panel=Some(Panel::Install),
                        Some("diagnostics")=>dashboard::open_diagnostics(s,super::diagnostics_state::Page::Overview),
                        Some("compatibility")=>s.panel=Some(Panel::Compatibility),
                        Some("executable")=>s.panel=Some(Panel::Executable),
                        Some("settings")=>s.tab=WorkspaceTab::Settings,
                        Some("files")=>s.panel=Some(Panel::Files),
                        Some("launch")=>super::management::review_launch(s),
                        Some("undo")=>s.request_undo(),
                        Some("mark")=>{
                            if !s.marking {s.selected_ids.clear();}
                            s.marking=true;
                            s.select_with_mods(&id,rune::Mods::default());
                        }
                        _=>(),
                    }
                });
                return;
            }
            let targets = s.selected_ids.clone();
            let installs = s.games.iter().filter(|game| targets.contains(&game.id) && game.install.is_none()).count();
            let uninstalls = s.games.iter().filter(|game| targets.contains(&game.id) && game.install.is_some()).count();
            let title = if targets.len() == 1 {
                s.games
                    .iter()
                    .find(|game| targets.contains(&game.id))
                    .map(|game| game.name.clone())
                    .unwrap_or_else(|| "1 game".to_string())
            } else {
                format!("{} games", targets.len())
            };
            let menu = PopupMenu::new()
                .item(PopupItem::new("title", title).enabled(false))
                .separator()
                .item(PopupItem::new("install", if installs > 0 { format!("Install mod (+{installs})") } else { "Install mod".to_string() }).enabled(installs > 0))
                .item(PopupItem::new("uninstall", if uninstalls > 0 { format!("Uninstall mod (-{uninstalls})") } else { "Uninstall mod".to_string() }).enabled(uninstalls > 0).destructive(true))
                .item(PopupItem::new("clear", "Clear selection").enabled(!targets.is_empty()));
            picker::context(s,tx,menu, press, move |s: &mut UiState, picked: Option<&str>, _tx: &mut Tx| {
                match picked {
                    Some("install") => {
                        let ids = bulk_state::selected_install_ids(s);
                        bulk_state::begin_install(s, ids);
                    }
                    Some("uninstall") => {
                        let ids = bulk_state::selected_uninstall_ids(s);
                        bulk_state::begin_uninstall(s, ids);
                    }
                    Some("clear") => s.clear_selection(),
                    _ => {}
                }
            });
}

pub(super) fn art_box(state: &UiState, game: &GameEntry, width: f32, height: f32, font_size: f32) -> El {
    let mut art = el()
        .key(format!("art-{}", game.id))
        .w(width)
        .h(height)
        .shrink()
        .radius(6.0)
        .fill(elevated())
        .border(1.0, line());
    if let Some(image) = state.covers.get(&game.id).and_then(|slot| slot.image.as_ref()) {
        art = art.child(super::motion::fade(el().key("cover-image").size(width,height).radius(6.0)
            .pixels_fit(image.pixels(), SurfaceFit::Fill),0.0,0.56,0.0));
    } else {
        art = art.center().child(
            text(initials(&game.name))
                .font(rune::tok::TextStyle::new(font_size, 500.0).mono().tracking(0.5))
                .color(dim()),
        );
    }
    let id = game.id.clone();
    art.on_visible(move |s: &mut UiState, on: bool, _tx: &mut Tx| {
        if on {
            s.ensure_cover(&id);
        }
    })
}

fn workspace(state: &UiState, cx: &mut Cx<UiState>, rail_w: f32, compact: bool) -> El {
    let base = col().key("workspace").w_full().grow(1.0).min_h(0.0);
    if state.scan.is_none() && state.phase == LoadPhase::Loading {
        let progress = state.scan_progress.as_ref();
        let phase = progress
            .map(|value| value.stage.clone())
            .unwrap_or_else(|| "Preparing library".to_string());
        let fraction = progress.map(|value| value.fraction()).unwrap_or(0.0);
        let count = progress
            .filter(|value| value.total > 0)
            .map(|value| format!("{} / {}", value.done, value.total))
            .unwrap_or_default();
        let card_w = (cx.window_size().0 - rail_w - if compact { 36.0 } else { 64.0 }).clamp(180.0, 420.0);
        return base
            .key("workspace-loading")
            .child(
                el()
                    .w_full()
                    .h_full()
                    .center()
                    .padding(if compact { 16.0 } else { 24.0 })
                    .child(
                        col()
                            .w_full()
                            .max_w(card_w)
                            .gap(0.0)
                            .child(
                                el().size(36.0, 36.0).center().radius(6.0)
                                    .fill(raised()).border(1.0, line())
                                    .child(icons::glyph(icons::REFRESHCW, 17.0, accent())),
                            )
                            .child(el().h(14.0))
                            .child(text("Scanning your game library").font(rune::tok::TextStyle::new(15.0, 600.0).tracking(-0.15)).color(ink()))
                            .child(el().h(7.0))
                            .child(
                                text("Checking game folders and graphics files. The first scan takes a moment; later launches use the saved list.")
                                    .font(BODY_12.lh(19.5)).color(muted()).wrap().w_full(),
                            )
                            .child(el().h(18.0))
                            .child(progress_bar("loading-progress", card_w, fraction))
                            .child(el().h(8.0))
                            .child(
                                row().w_full().gap(8.0).items_center()
                                    .child(text(phase).font(SMALL_11).color(muted()).grow(1.0).shrink().truncate())
                                    .child(text(count).font(MONO_SMALL).color(dim())),
                            ),
                    ),
            );
    }
    if let LoadPhase::Error(message) = &state.phase {
        return base.child(empty_frame(
            icons::TRIANGLEALERT,
            "Scan failed",
                col()
                    .gap(6.0)
                    .child(text("The app could not read the Steam libraries.").font(BODY_12.lh(19.5)).color(muted()).wrap())
                    .child(text(message.clone()).font(MONO).color(dim()).wrap()),
            row().child(
                widgets::button("retry-scan", "Try again", ButtonKind::Primary, true, state.scanning)
                    .on_press(|s: &mut UiState, _tx: &mut Tx| super::state::request_refresh(s)),
            ),
        ));
    }
    if state.games.is_empty() {
        let steam_missing = state
            .scan
            .as_ref()
            .is_some_and(|scan| scan.scan.steam_path.is_none());
        if steam_missing {
            return base.child(empty_frame(
                icons::HARDDRIVE,
                "Steam not found",
                col()
                    .gap(6.0)
                    .child(
                        text("No Steam installation turned up in the usual places, so there is nothing to list. You can still point the app at a game by hand.")
                            .font(BODY_12.lh(19.5))
                            .color(muted())
                            .wrap(),
                    )
                    .child({
                        let line = "Pick the folder that holds the game executable, for example D:\\Games\\Trepang2 or an Unreal Binaries\\Win64 folder.";
                        let mut spans = Vec::new();
                        for token in ["D:\\Games\\Trepang2", "Binaries\\Win64"] {
                            if let Some(start) = line.find(token) {
                                spans.push(Span::new(start, start + token.len()).mono());
                            }
                        }
                        text(line).font(BODY_12.lh(19.5)).color(dim()).wrap().spans(spans)
                    }),
                row().gap(8.0)
                    .child(
                        widgets::button_with_icon("empty-add-game", "Add game folder", ButtonKind::Primary, true, state.adding, Some(icons::glyph(icons::FOLDEROPEN, 12.0, accent_ink())))
                            .on_press(|s: &mut UiState, tx: &mut Tx| choose_add_game(s, tx)),
                    )
                    .child(widgets::button("empty-rescan", "Rescan", ButtonKind::Ghost, true, state.scanning).on_press(|s: &mut UiState, _tx: &mut Tx| super::state::request_refresh(s))),
            ));
        }
        return base.child(empty_frame(
            icons::FOLDEROPEN,
            "No games installed",
                col().gap(6.0).child(
                    text("Steam is installed, but none of its libraries contain a game manifest yet. Install a game through Steam and rescan, or add a folder by hand.")
                    .font(BODY_12.lh(19.5))
                    .color(muted())
                    .wrap(),
            ),
            row().gap(8.0)
                .child(
                    widgets::button_with_icon("empty-add-game", "Add game folder", ButtonKind::Primary, true, state.adding, Some(icons::glyph(icons::FOLDEROPEN, 12.0, accent_ink())))
                        .on_press(|s: &mut UiState, tx: &mut Tx| choose_add_game(s, tx)),
                )
                .child(widgets::button("empty-rescan", "Rescan", ButtonKind::Ghost, true, state.scanning).on_press(|s: &mut UiState, _tx: &mut Tx| super::state::request_refresh(s))),
        ));
    }
    let Some(game) = state.selected_game() else {
        return base.child(
            el()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .center()
                .padding(24.0)
                .child(
                    text("Select a game from the list to get started.")
                        .font(BODY_12)
                        .color(dim()),
                ),
        );
    };

    let (width,height)=cx.window_size();
    let available=if rail_w==0.0 {width} else {width-rail_w-1.0};
    if state.tab!=WorkspaceTab::Settings {
        return base.child(dashboard::view(state,game,available,width,height));
    }
    let editor=col().key("studio").w_full().grow(1.0).min_h(0.0)
        .child(dashboard::editor_header(state,game,available,height))
        .child(settings_view::view(state,cx,available,game));
    base.child(super::motion::fade(editor,0.0,0.58,0.56))
}

fn empty_frame(icon_path: &str, title: &str, body: El, actions: El) -> El {
    el()
        .key("workspace-empty")
        .w_full()
        .grow(1.0)
        .items_center()
        .justify_center()
        .padding(24.0)
        .child(
            col()
                .w_full()
                .max_w(440.0)
                .gap(0.0)
                .child(
                    el().size(36.0, 36.0)
                        .center()
                        .radius(6.0)
                        .fill(raised())
                        .border(1.0, line())
                        .child(icons::glyph(icon_path, 17.0, muted())),
                )
                .child(el().h(12.0))
                .child(text(title).font(rune::tok::TextStyle::new(15.0, 600.0).tracking(-0.15)).color(ink()))
                .child(el().h(6.0))
                .child(body)
                .child(el().h(16.0))
                .child(actions),
        )
}

pub(super) fn components(state:&UiState,game:&GameEntry) -> El {
    let c=&game.compat;
    let mut list=desk::group(state);
    for (index,(label,found)) in [("DLSS-G",c.has_frame_gen),("Streamline",c.has_streamline),
        ("Super Resolution",c.has_super_res),("OptiScaler",c.has_opti_scaler),("Vulkan",c.has_vulkan),
        ("DLSS 5 provider",c.has_dlss5),("Extra runtime",c.has_streamline_folder),("64-bit executable",c.bits==64)].into_iter().enumerate() {
        if index>0 {list=list.child(desk::separator());}
        let unknown=game.exe_path.is_none() || (index==7 && c.bits==0);
        let status=if found {"Detected"} else if unknown {"Unknown"} else {"Not detected"};
        list=list.child(desk::entry(if found {icons::CHECK} else {icons::INFO},label,"",desk::value(status,if found {success()} else {muted()})));
    }
    let mut body=col().gap(14.0).child(text("Beside the selected executable").font(BODY_MED).color(ink())).child(list);
    for note in &c.notes {body=body.child(settings_view::notice(note));}
    body.child(settings_view::notice("Folder scans use component filenames and executable hints. They cannot establish that the game will load a component."))
}

fn proxy_label(option: &ProxyOption) -> String {
    match option.state.as_str() {
        "ours" => format!("{} (installed)", option.name),
        "bink" => format!("{} (bink route)", option.name),
        _ => option.name.clone(),
    }
}

pub(super) fn proxy_menu(state: &UiState) -> Picker {
    let menu=PopupMenu::picker(state.proxy_options.iter().map(|p|(p.name.clone(),proxy_label(p))),&state.dll_name);
    Picker::new(menu,"proxy-trigger",|s,pick,_| {
        if let Some(name)=pick.filter(|name|s.proxy_options.iter().any(|p|p.name==*name)) {s.dll_name=name.into();}
    })
}

fn footer(state: &UiState, compact: bool, height:f32) -> El {
    let gpu=state.scan.as_ref().map(|scan| &scan.gpu);
    let name=gpu.map(|g| g.name.as_str()).filter(|s| !s.is_empty()).unwrap_or(if gpu.is_some() {"Unknown adapter"} else {"Detecting GPU"});
    let hardware=row().key("hardware").role("button").label("Hardware and release details")
        .focusable(true).press_on_return().items_center().gap(8.0).shrink().min_w(0.0).h_full()
        .child(icons::glyph(icons::GPU,19.0,soft()))
        .hover_group_pointer().child(text(name.to_string()).font(BODY_12).color(soft()).group_color(ink()).shrink().truncate())
        .on_press(|s:&mut UiState|s.panel=Some(Panel::Hardware));
    let mut bar=row().w_full().h(height).px(if compact {12.0} else {20.0}).items_center().gap(14.0).fill(chrome()).child(hardware);
    let activity=super::updates::activity(state);
    if !compact && activity.is_none() {
        if let Some(version)=gpu.and_then(|g| g.driver.as_ref()) {
            bar=bar.child(widgets::vline()).child(text(format!("Driver {version}")).font(BODY_12).color(muted()));
        }
    }
    bar=bar.child(el().grow(1.0));
    if let Some(message)=activity {
        let mut status=super::updates::indicator(message).h_full();
        if state.auto_update_busy || state.app_check_busy {
            status=status.role("button").focusable(true).press_on_return().on_press(|s:&mut UiState| {
                s.panel=Some(if s.auto_update_busy {Panel::Updates} else {Panel::Application});
            });
        }
        bar=bar.child(status);
    } else if !compact {
        let outdated=state.filter_count(RailFilter::Updates);
        let (status,color)=match &state.release {
            _ if state.updates.package_error.is_some() => ("Package rejected".into(),warn()),
            _ if state.release_failed => ("Release check offline".into(),warn()),
            None => ("Check updates".into(),muted()),
            Some(_) if outdated>0 => (format!("{outdated} outdated"),warn()),
            Some(r) => (format!("Mod {} up to date",r.tag),success()),
        };
        bar=bar.child(row().key("mod-status").role("button").label(status.clone()).focusable(true).press_on_return()
            .items_center().gap(7.0).h_full().child(icons::glyph(if color==success() { icons::CIRCLECHECK } else { icons::INFO },15.0,color))
            .child(text(status).font(BODY_12).color(muted())).on_press(|s:&mut UiState| s.panel=Some(Panel::Updates)));
    }
    bar.child(widgets::vline()).child(text(concat!("v",env!("CARGO_PKG_VERSION"))).key("build").font(BODY_12).color(muted())
        .role("button").label("Application updates").focusable(true).press_on_return().on_press(|s:&mut UiState| s.panel=Some(Panel::Application)))
}

fn hardware_details(state: &UiState,width:f32,height:f32) -> El {
    let scan = state.scan.as_ref();
    let gpu = scan.map(|scan| &scan.gpu);
    let cached = state
        .release
        .as_ref()
        .and_then(|release| release.cached_version.clone())
        .unwrap_or_else(|| "none".to_string());
    let family = gpu.map(|gpu| match gpu.family.as_str() {
        "ada" => "Ada",
        "ampere" => "Ampere",
        "turing" => "Turing",
        "blackwell" => "Blackwell",
        "other" => "other",
        _ => "unknown",
    });
    let releases_url = state
        .release
        .as_ref()
        .map(|release| release.page_url.clone())
        .unwrap_or_else(|| "https://github.com/dashdogy/MFG-Unlocker/releases".to_string());
    let name=gpu.map_or("Detecting GPU",|g|g.name.as_str());
    let driver=gpu.and_then(|g|g.driver.as_deref()).map_or_else(||"Driver unknown".into(),|v|format!("Driver {v}"));
    let ceiling=gpu.filter(|g|g.max_multiplier>1).map_or_else(||"Unknown".into(),|g|format!("{}x",g.max_multiplier));
    let latest=state.release.as_ref().map_or("Release unavailable".into(),|r|format!("Latest release: {}",r.tag));
    let details=desk::group(state)
        .child(desk::entry(icons::CPU,name,&driver,desk::value(family.unwrap_or("Unknown"),ink())))
        .child(desk::separator()).child(desk::entry(icons::GAUGE,"GPU multiplier ceiling","Per-game profiles may impose a lower limit.",desk::value(ceiling,ink())))
        .child(desk::separator()).child(desk::entry(icons::LAYERS,"Cached mod",&latest,desk::value(cached,ink())))
        .child(desk::separator()).child(desk::entry(desk::MONITOR,"Application","Windows",desk::value(concat!("v",env!("CARGO_PKG_VERSION")),ink())));
    let actions=row().w_full().gap(10.0).flex_wrap()
        .child(widgets::button_with_icon("hardware-updates","Check updates",ButtonKind::Secondary,false,false,Some(icons::glyph(icons::DOWNLOAD,16.0,soft())))
            .on_press(|s:&mut UiState|s.panel=Some(Panel::Updates)))
        .child(desk::link("footer-releases","Releases",&releases_url))
        .child(desk::link("footer-source","Source","https://github.com/dashdogy/MFG-Unlocker"));
    let body=col().gap(14.0).child(text("Graphics hardware").font(BODY_MED).color(soft())).child(details).child(actions);
    desk::Desk{title:"Hardware and releases",subtitle:"Hardware detected during the last library scan".into(),icon:icons::CPU,origin:"hardware",tabs:None,body,footer:desk::actions(None,None)}.show(state,width,height)
}
