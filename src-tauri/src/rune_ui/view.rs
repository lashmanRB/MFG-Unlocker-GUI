use rune::{
    Align, Cx, El, FileDialogOptions, Link, LinkPaint, PointerPress, PopupItem, PopupMenu,
    ScrollSpec, Side, Span, SurfaceFit, Tx, col, el, hairline, row, text, text_input,
};

use std::path::Path;

use crate::model::{GameEntry, ProxyOption, MOD_DATA_DIR};

use super::format::{
    format_bytes, format_gigabytes, initials, library_label, middle_truncate, relative_time,
};
use super::diagnostics_state;
use super::diagnostics_view;
use super::bulk_state;
use super::bulk_view;
use super::icons;
use super::notes;
use super::state::{
    InstallDialogMode, LoadPhase, PendingIntent, RailFilter, ToastTone, UiState, WorkspaceTab,
};
use super::settings_state;
use super::settings_view;
use super::theme::*;
use super::widgets::{self, ButtonKind, Tone};
use super::wizard_view;

pub fn view(state: &UiState, cx: &mut Cx<UiState>) -> El {
    cx.zoom(state.zoom);
    let (width, height) = cx.window_size();
    let compact = width < 700.0;
    let rail_w = if compact { 190.0 } else if width < 920.0 { 248.0 } else { 312.0 };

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
                .child(topbar(state, compact))
                .child(hairline(line()).w_full())
                .child(scan_status(state, width, compact))
                .child(
                    row()
                        .w_full()
                        .grow(1.0)
                        .min_h(0.0)
                        .child(rail(state, rail_w))
                        .child(el().w(1.0).h_full().fill(line()))
                        .child(
                            col()
                                .grow(1.0)
                                .shrink()
                                .h_full()
                                .min_w(0.0)
                                .min_h(0.0)
                                .child(workspace(state, cx, rail_w, compact))
                                .child(hairline(line()).w_full())
                                .child(footer(state, compact)),
                        ),
                ),
        );
    let mut root = col()
        .key("root")
        .w_full()
        .h_full()
        .on_button(|s: &mut UiState, button, tx: &mut Tx| {
            settings_state::capture_button(s, button, tx)
        })
        .child(base);
    if state.proxy_menu_open {
        root = root.child(
            el()
                .key("proxy-backdrop")
                .role("none")
                .w_full()
                .h_full()
                .anchored_backdrop("proxy-trigger")
                .press_on_down()
                .wheel_dismiss_below(true)
                .on_press(|s: &mut UiState, _tx: &mut Tx| s.proxy_menu_open = false)
                .on_secondary_press(|s: &mut UiState, _: PointerPress, _tx: &mut Tx| {
                    s.proxy_menu_open = false
                }),
        );
        root = root.child(proxy_menu(state));
    }
    if state.install_dialog != InstallDialogMode::None {
        root = root.child(install_dialog(state, height));
    }
    if state.bulk.is_some() {
        root = root.child(bulk_view::dialog(state, (width - 32.0).max(280.0), height));
    }
    if state.pending_intent.is_some() {
        root = root.child(pending_dialog(state, height));
    }
    if state.app_update.is_some() {
        root = root.child(app_update_dialog(state, height));
    }
    if state.wizard.is_some() {
        if let Some(game) = state.selected_game() {
            root = root.child(wizard_view::dialog(state, cx, game));
        }
    }
    if state.settings.capture.is_some() {
        root = root.child(capture_overlay());
    }
    if !state.toasts.is_empty() {
        root = root.child(toasts_overlay(state));
    }
    root
}

fn progress_bar(key: &str, width: f32, fraction: f32) -> El {
    let width = width.max(1.0);
    let filled = (width * fraction.clamp(0.0, 1.0)).max(if fraction > 0.0 { 2.0 } else { 0.0 });
    row()
        .key(key)
        .w(width)
        .h(4.0)
        .radius(2.0)
        .fill(line_strong().alpha(0.65))
        .child(
            el()
                .key(format!("{key}-fill"))
                .w(filled)
                .h(4.0)
                .radius(2.0)
                .fill(accent()),
        )
}

fn scan_status(state: &UiState, width: f32, compact: bool) -> El {
    if !state.scanning {
        return el().key("scan-status").w_full().h(0.0);
    }
    let progress = state.scan_progress.as_ref();
    let stage = progress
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
        .child(text(stage.clone()).font(BODY_12).color(ink()).grow(1.0).shrink().truncate());
    if !count.is_empty() {
        info = info.child(text(count).font(MONO_SMALL).color(muted()));
    }
    col()
        .key("scan-status")
        .role("status")
        .label(format!("Scanning library: {stage}"))
        .w_full()
        .h(42.0)
        .justify_center()
        .gap(5.0)
        .px(pad)
        .fill(elevated().alpha(0.55))
        .child(info)
        .child(progress_bar("scan-progress", (width - pad * 2.0).max(1.0), fraction))
}

fn toasts_overlay(state: &UiState) -> El {
    let mut items = col()
        .key("toasts")
        .pin(None, Some(12.0), Some(40.0), None)
        .w(318.0)
        .gap(6.0);
    for toast in &state.toasts {
        let (icon, color, border) = match toast.tone {
            ToastTone::Ok => (icons::CIRCLECHECK, accent(), line()),
            ToastTone::Warn => (icons::TRIANGLEALERT, warn(), line()),
            ToastTone::Error => (icons::CIRCLEALERT, danger(), danger().alpha(0.4)),
            ToastTone::Info => (icons::INFO, muted(), line()),
        };
        let id = toast.id;
        items = items.child(
            row()
                .key(format!("toast-{id}"))
                .role("status")
                .w_full()
                .items_start()
                .gap(8.0)
                .px(10.0)
                .py(8.0)
                .radius(6.0)
                .fill(elevated())
                .border(1.0, border)
                .child(el().pt(1.0).child(icons::glyph(icon, 14.0, color)))
                .child(
                    text(toast.message.clone())
                        .font(BODY_12)
                        .color(ink())
                        .grow(1.0)
                        .shrink()
                        .wrap(),
                )
                .child(
                    el().key(format!("toast-dismiss-{id}"))
                        .role("button")
                        .label("Dismiss")
                        .focusable(true)
                        .size(16.0, 16.0)
                        .mr(-4.0)
                        .center()
                        .radius(3.0)
                        .hover_fill(hover())
                        .on_press(move |s: &mut UiState, _tx: &mut Tx| s.dismiss_toast(id))
                        .child(icons::glyph(icons::X, 12.0, dim())),
                ),
        );
    }
    items
}

fn capture_overlay() -> El {
    el()
        .key("key-capture-catcher")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .focusable(true)
        .autofocus()
        .fill(rune::Color::TRANSPARENT)
        .on_press(|s: &mut UiState, _tx: &mut Tx| {
            settings_state::cancel_capture(s, "Capture cancelled by click.");
        })
        .on_focus_lost(|s: &mut UiState, _tx: &mut Tx| {
            settings_state::cancel_capture(s, "Capture cancelled by focus loss.");
        })
}

fn discard_pending(state: &mut UiState, tx: &mut Tx) {
    let Some(intent) = state.pending_intent.take() else { return };
    match intent {
        PendingIntent::Select(id) => state.select_game(&id),
        PendingIntent::Add => choose_add_game_now(state, tx),
        PendingIntent::Rescan => {
            if let Some(saved) = state.settings.saved.clone() {
                state.settings.form = Some(saved);
                state.settings.sync_buffers();
            }
            state.settings.warnings.clear();
            state.settings.save_error = None;
            state.settings.capture = None;
            super::state::start_refresh(state);
        }
    }
}

fn pending_dialog(state: &UiState, height: f32) -> El {
    let Some(pending) = &state.pending_intent else {
        return el().key("pending-dialog-missing");
    };
    let selected = state.selected_game();
    let selected_name = selected.map(|game| game.name.clone()).unwrap_or_else(|| "this game".to_string());
    let message = match pending {
        PendingIntent::Rescan => format!("Rescanning discards the unsaved settings for {selected_name}."),
        PendingIntent::Add => format!("Adding a game and switching to it discards the unsaved settings for {selected_name}."),
        PendingIntent::Select(id) => {
            let target = state
                .games
                .iter()
                .find(|game| game.id == *id)
                .map(|game| game.name.clone())
                .unwrap_or_else(|| "another game".to_string());
            format!("Opening {target} discards the unsaved settings for {selected_name}.")
        }
    };
    let focus_back = match pending {
        PendingIntent::Rescan => "refresh".to_string(),
        PendingIntent::Add => "add-game".to_string(),
        PendingIntent::Select(id) => format!("game-row-{id}"),
    };
    let panel = col()
        .key("pending-dialog")
        .w(470.0)
        .radius(6.0)
        .fill(elevated())
        .border(1.0, line_strong())
        .modal_tx(true, |s: &mut UiState, _: &mut Tx| s.pending_intent = None)
        .on_escape(|s: &mut UiState, _: &mut Tx| s.pending_intent = None)
        .focus_return(focus_back)
        .child(
            row().w_full().h(40.0).px(14.0).items_center().justify_between()
                .child(
                    text("Unsaved settings")
                        .font(rune::tok::TextStyle::new(13.0, 600.0).tracking(-0.13))
                        .color(ink()),
                )
                .child(
                    el().key("pending-close-x").role("button").label("Close")
                        .focusable(true).size(24.0, 24.0).center().radius(4.0).hover_fill(hover())
                        .on_press(|s: &mut UiState, _tx: &mut Tx| s.pending_intent = None)
                        .child(icons::glyph(icons::X, 13.0, dim())),
                ),
        )
        .child(hairline(line()).w_full())
        .child(
            col().w_full().px(14.0).py(12.0).gap(8.0)
                .max_h((height - 138.0).max(80.0))
                .scroll(ScrollSpec { stick_bottom: false })
                .child(text(message).font(BODY_12.lh(19.5)).color(muted()).wrap().w_full())
                .child(text("The changes on the settings form have not been written to the mod's files yet.").font(BODY_12.lh(19.5)).color(dim()).wrap().w_full()),
        )
        .child(hairline(line()).w_full())
        .child(
            row().w_full().justify_end().gap(8.0).px(14.0).py(10.0)
                .child(
                    widgets::button("pending-stay", "Stay", ButtonKind::Ghost, true, false)
                        .on_press(|s: &mut UiState, _tx: &mut Tx| s.pending_intent = None),
                )
                .child(
                    widgets::button("pending-discard", "Discard", ButtonKind::Danger, true, false)
                        .on_press(|s: &mut UiState, tx: &mut Tx| discard_pending(s, tx)),
                ),
        );
    el().key("pending-backdrop")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .center()
        .fill(bg().alpha(0.85))
        .child(panel)
}

fn app_update_dialog(state: &UiState, height: f32) -> El {
    let Some(update) = &state.app_update else {
        return el().key("app-update-missing");
    };
    let installing = state.app_update_installing;
    let lines: Vec<&str> = update
        .notes
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#') && !line.starts_with('<'))
        .take(8)
        .collect();
    let mut body = col().w_full().gap(12.0);
    let mut versions = col().w_full().radius(5.0).border(1.0, line()).fill(bg().alpha(0.4)).px(12.0).py(6.0);
    versions = versions
        .child(
            row().w_full().justify_between().gap(16.0).py(4.0)
                .child(text("Installed").font(SMALL_11).color(muted()))
                .child(text(update.current.clone()).font(SMALL.mono()).color(dim())),
        )
        .child(hairline(line().alpha(0.4)).w_full())
        .child(
            row().w_full().justify_between().gap(16.0).py(4.0)
                .child(text("Available").font(SMALL_11).color(muted()))
                .child(text(update.latest.clone()).font(SMALL.mono()).color(accent())),
        );
    body = body.child(versions);
    if !lines.is_empty() {
        let mut changes = col().w_full().gap(4.0);
        for line in lines {
            changes = changes.child(text(line).font(SMALL).color(muted()).wrap().w_full());
        }
        body = body
            .child(
                col().w_full().gap(6.0)
                    .child(text("WHAT CHANGED").font(LABEL.tracking(0.44)).color(dim()))
                    .child(
                        col().key("app-update-notes").w_full().max_h(132.0)
                            .scroll(ScrollSpec { stick_bottom: false })
                            .radius(5.0).border(1.0, line().alpha(0.6)).fill(bg().alpha(0.4))
                            .px(12.0).py(8.0).child(changes),
                    ),
            );
    }
    body = body.child(
        text("The app closes and starts the new version on its own. Installed games, the mod and your settings stay untouched.")
            .font(SMALL_11).color(muted()).wrap().w_full(),
    );
    if let Some(error) = &state.app_update_error {
        body = body.child(widgets::callout(Tone::Danger, text(error.clone()).font(SMALL).color(muted()).wrap().w_full()));
    }
    let panel = col()
        .key("app-update-dialog")
        .w(470.0)
        .radius(6.0)
        .fill(elevated())
        .border(1.0, line_strong())
        .modal_tx(true, |s: &mut UiState, _: &mut Tx| {
            if !s.app_update_installing {
                super::state::dismiss_app_update(s);
            }
        })
        .on_escape(|s: &mut UiState, _: &mut Tx| {
            if !s.app_update_installing {
                super::state::dismiss_app_update(s);
            }
        })
        .child(
            row().w_full().h(40.0).px(14.0).items_center().justify_between()
                .child(
                    text(format!("Version {} is out", update.latest))
                        .font(rune::tok::TextStyle::new(13.0, 600.0).tracking(-0.13))
                        .color(ink()),
                )
                .child(
                    el().key("app-update-close")
                        .role("button")
                        .label("Close")
                        .focusable(!installing)
                        .size(24.0, 24.0)
                        .center()
                        .radius(4.0)
                        .hover_fill(hover())
                        .disabled(installing)
                        .on_press(|s: &mut UiState, _tx: &mut Tx| {
                            if !s.app_update_installing {
                                super::state::dismiss_app_update(s);
                            }
                        })
                        .child(icons::glyph(icons::X, 13.0, dim())),
                ),
        )
        .child(hairline(line()).w_full())
        .child(
            col().w_full().px(14.0).py(12.0)
                .max_h((height - 138.0).max(80.0))
                .scroll(ScrollSpec { stick_bottom: false })
                .child(body),
        )
        .child(hairline(line()).w_full())
        .child(
            row().w_full().justify_end().gap(8.0).px(14.0).py(10.0)
                .child(
                    widgets::button("app-update-later", "Later", ButtonKind::Ghost, true, installing)
                        .on_press(|s: &mut UiState, _tx: &mut Tx| super::state::dismiss_app_update(s)),
                )
                .child(
                    widgets::button("app-update-install", "Update and restart", ButtonKind::Secondary, true, installing)
                        .on_press(|s: &mut UiState, _tx: &mut Tx| super::state::install_app_update(s)),
                ),
        );
    el().key("app-update-backdrop")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .center()
        .fill(bg().alpha(0.85))
        .child(panel)
}

fn topbar(state: &UiState, compact: bool) -> El {
    let mut actions = row().gap(8.0).items_center();

    let outdated = state
        .games
        .iter()
        .filter(|game| {
            game.install.as_ref().is_some_and(|install| {
                state
                    .release
                    .as_ref()
                    .is_some_and(|release| install.version.as_deref() != Some(release.tag.as_str()))
            })
        })
        .count();
    if outdated > 0 && state.release.is_some() {
        let busy = state.updating_all || state.auto_update_busy;
        let target = state
            .release
            .as_ref()
            .map(|release| release.tag.as_str())
            .unwrap_or("the newest build");
        let help = format!(
            "Update {} to {target}",
            if outdated == 1 {
                "one modded game".to_string()
            } else {
                format!("{outdated} modded games")
            }
        );
        actions = actions.child(
            widgets::button_with_icon(
                "update-all",
                format!("Update all ({outdated})"),
                ButtonKind::Secondary,
                true,
                busy || state.scanning,
                Some(icons::glyph(icons::DOWNLOAD, 12.0, ink())),
            )
            .help(help)
            .on_press(|s: &mut UiState, _tx: &mut Tx| {
                if s.updating_all || s.auto_update_busy {
                    return;
                }
                s.updating_all = true;
                super::state::start_auto_update(s, false);
            }),
        );
    }

    actions = actions.child(
        widgets::button_with_icon(
            "refresh",
            "Refresh",
            ButtonKind::Secondary,
            true,
            state.refreshing || state.scanning || state.adding,
            Some(icons::glyph(icons::REFRESHCW, 12.0, ink())),
        )
        .on_press(|s: &mut UiState, _tx: &mut Tx| super::state::request_refresh(s)),
    );
    actions = actions.child(
        widgets::button_with_icon(
            "add-game",
            "Add game",
            ButtonKind::Secondary,
            true,
            state.adding,
            Some(icons::glyph(icons::PLUS, 13.0, ink())),
        )
        .on_press(|s: &mut UiState, tx: &mut Tx| choose_add_game(s, tx)),
    );

    let mut left = row().gap(10.0).items_center();
    left = left.child(app_mark());
    left = left.child(
        text("MFG UNLOCKER")
            .font(TOP_TITLE.tracking(1.0))
            .color(ink()),
    );
    if let Some(release) = &state.release {
        left = left.child(
            text(&release.tag)
                .font(MONO_SMALL)
                .color(muted())
                .px(6.0)
                .py(2.0)
                .radius(3.0)
                .fill(raised())
                .border(1.0, line()),
        );
    } else if state.release_failed {
        left = left.child(
            text("release offline")
                .font(MONO_SMALL)
                .color(warn().alpha(0.9))
                .px(6.0)
                .py(2.0)
                .radius(3.0)
                .border(1.0, warn().alpha(0.25)),
        );
    }

    if compact {
        col()
            .key("topbar")
            .w_full()
            .px(8.0)
            .py(6.0)
            .gap(6.0)
            .fill(bg())
            .child(
                row().w_full().gap(8.0).items_center()
                    .child(left)
                    .child(el().grow(1.0))
                    .child(zoom_control(state)),
            )
            .child(row().w_full().justify_end().gap(6.0).child(actions))
    } else {
        row()
            .key("topbar")
            .w_full()
            .h(48.0)
            .px(12.0)
            .gap(12.0)
            .items_center()
            .fill(bg())
            .child(left)
            .child(el().grow(1.0))
            .child(
                row()
                    .gap(8.0)
                    .items_center()
                    .child(zoom_control(state))
                    .child(actions),
            )
    }
}

fn app_mark() -> El {
    let bar = |key: &'static str, left: f32, top: f32, color: rune::Color| {
        el()
            .key(key)
            .absolute(left, top)
            .w(10.35)
            .h(5.4)
            .radius(1.53)
            .fill(color)
    };
    el()
        .key("app-mark")
        .w(18.0)
        .h(18.0)
        .child(bar("app-mark-top", 0.45, 1.35, line_strong()))
        .child(bar("app-mark-middle", 3.15, 6.3, dim()))
        .child(bar("app-mark-bottom", 5.85, 11.25, accent()))
}

fn zoom_menu(zoom: f32) -> PopupMenu {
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

fn zoom_control(state: &UiState) -> El {
    let percent = (state.zoom * 100.0).round() as u32;
    let out_off = state.zoom <= 0.75;
    let in_off = state.zoom >= 1.75;
    let step = |key: &'static str, label: &'static str, path: &'static str, delta: f32, off: bool| {
        let mut b = el()
            .key(key)
            .role("button")
            .label(label)
            .focusable(!off)
            .press_on_return()
            .w(24.0)
            .h(28.0)
            .center()
            .hover_fill(hover())
            .disabled(off)
            .child(icons::glyph(path, 11.0, if off { dim().alpha(0.4) } else { muted() }));
        if !off {
            b = b.on_press(move |s: &mut UiState| s.next_zoom(delta));
        }
        b
    };
    row()
        .key("zoom-control")
        .h(28.0)
        .items_center()
        .radius(5.0)
        .fill(raised())
        .border(1.0, line())
        .child(step("zoom-out", "Zoom out", icons::MINUS, -0.05, out_off))
        .child(el().w(1.0).h(28.0).fill(line()))
        .child(
            el()
                .key("zoom-percent")
                .role("button")
                .label(format!("Zoom level {percent} percent"))
                .focusable(true)
                .press_on_return()
                .w(42.0)
                .h(28.0)
                .center()
                .hover_fill(hover())
                .help(format!("UI zoom {percent}%"))
                .on_press(|s: &mut UiState, tx: &mut Tx| {
                    let menu = zoom_menu(s.zoom);
                    tx.popup_menu(menu, "zoom-percent", |s: &mut UiState, picked: Option<&str>, _tx: &mut Tx| {
                        match picked {
                            Some("reset") => s.set_zoom(1.0),
                            Some(id) => {
                                if let Ok(value) = id.parse::<f32>() {
                                    s.set_zoom(value / 100.0);
                                }
                            }
                            None => {}
                        }
                    });
                })
                .child(
                    text(format!("{percent}%"))
                        .key("zoom-percent-label")
                        .font(MONO_SMALL)
                        .color(muted()),
                ),
        )
        .child(el().w(1.0).h(28.0).fill(line()))
        .child(step("zoom-in", "Zoom in", icons::PLUS, 0.05, in_off))
}

fn choose_add_game(state: &mut UiState, tx: &mut Tx) {
    if state.settings.dirty() {
        state.pending_intent = Some(PendingIntent::Add);
    } else {
        choose_add_game_now(state, tx);
    }
}

fn choose_add_game_now(_state: &mut UiState, tx: &mut Tx) {
    tx.open_folder(
        FileDialogOptions {
            title: "Select the folder that contains the game".into(),
            add_to_recent: false,
            ..FileDialogOptions::default()
        },
        |s: &mut UiState, result, tx| match result {
            Ok(Some(path)) => s.start_add_manual_game(path),
            Ok(None) => {}
            Err(error) => s.push_toast(tx, ToastTone::Error, format!("Could not open the folder picker: {error}")),
        },
    );
}

fn rail(state: &UiState, width: f32) -> El {
    let options = [
        (RailFilter::All, "All"),
        (RailFilter::Supported, "Compatible"),
        (RailFilter::Installed, "Installed"),
        (RailFilter::SceneFeed, "No DLSS"),
    ];
    let narrow = width < 300.0;
    let mut filters = col()
        .key("rail-filters")
        .gap(4.0)
        .w_full()
        .padding(4.0)
        .radius(5.0)
        .border(1.0, line())
        .fill(bg());
    for pair in options.chunks(2) {
        let mut row_line = row().gap(4.0).w_full();
        for (filter, name) in pair {
            row_line = row_line.child(filter_tab(*filter, name, state, narrow));
        }
        filters = filters.child(row_line);
    }
    let mut search = row()
        .w_full()
        .h(32.0)
        .gap(7.0)
        .items_center()
        .px(8.0)
        .radius(5.0)
        .fill(elevated())
        .border(1.0, line())
        .child(icons::glyph(icons::SEARCH, 13.0, dim()))
        .child(
            text_input(&state.search, BODY)
                .key("rail-search")
                .label("Search games")
                .placeholder("Search games", dim())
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
                .on_press(|s: &mut UiState| s.search.replace_text(""))
                .child(icons::glyph(icons::X, 12.0, dim())),
        );
    }

    let mut rail_col = col()
        .key("rail")
        .w(width)
        .h_full()
        .min_h(0.0)
        .fill(raised())
        .child(
            col()
                .w_full()
                .gap(8.0)
                .px(12.0)
                .py(10.0)
                .child(search)
                .child(filters),
        )
        .child(hairline(line()).w_full());

    if state.selected_ids.len() > 1 {
        let install_count = bulk_state::selected_install_ids(state).len();
        let uninstall_count = bulk_state::selected_uninstall_ids(state).len();
        let count_label = text(format!("{} selected", state.selected_ids.len())).font(MICRO.mono()).color(muted());
        let mut install_btn = widgets::button("rail-bulk-install", "Install", ButtonKind::Ghost, true, install_count == 0 || state.scanning)
            .on_press(|s: &mut UiState, _tx: &mut Tx| {
                let ids = bulk_state::selected_install_ids(s);
                bulk_state::begin_install(s, ids);
            });
        if install_count == 0 {
            install_btn = install_btn.help("Every selected game has the mod");
        }
        let mut uninstall_btn = widgets::button("rail-bulk-uninstall", "Uninstall", ButtonKind::Ghost, true, uninstall_count == 0 || state.scanning)
            .on_press(|s: &mut UiState, _tx: &mut Tx| {
                let ids = bulk_state::selected_uninstall_ids(s);
                bulk_state::begin_uninstall(s, ids);
            });
        if uninstall_count == 0 {
            uninstall_btn = uninstall_btn.help("No selected game has the mod");
        }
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
        if width < 230.0 {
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

    let visible = state.visible_games();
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
            "Nothing matches this filter."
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
        } else if !state.search.text.is_empty() {
            empty = empty.child(
                text("Clear search")
                    .font(BODY_12)
                    .color(muted())
                    .spans(vec![Span::new(0, "Clear search".len()).underline(line_strong())])
                    .role("button")
                    .focusable(true)
                    .on_press(|s: &mut UiState| s.search.replace_text("")),
            );
        }
        list = list.child(empty);
    } else {
        let mut rows = col().w_full();
        for (index, game) in visible.iter().enumerate() {
            rows = rows.child(game_row(state, game, narrow));
            if index + 1 < visible.len() {
                rows = rows.child(hairline(line().alpha(0.6)).w_full());
            }
        }
        list = list.child(rows);
    }

    rail_col
        .child(
            col()
                .key("rail-scroll")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec { stick_bottom: false })
                .child(list),
        )
}

fn filter_tab(filter: RailFilter, title: &str, state: &UiState, narrow: bool) -> El {
    let active = state.filter == filter;
    let count = state.filter_count(filter);
    let mut b = row()
        .key(format!("filter-{}", title.to_lowercase()))
        .role("button")
        .label(format!("{title}: {count} games"))
        .help(format!("{title}: {count} games"))
        .focusable(true)
        .press_on_return()
        .grow(1.0)
        .h(24.0)
        .center()
        .gap(if narrow { 2.0 } else { 4.0 })
        .radius(4.0)
        .fill(if active { elevated() } else { rune::Color::TRANSPARENT })
        .border(1.0, if active { line_strong() } else { rune::Color::TRANSPARENT })
        .on_press(move |s: &mut UiState| s.filter = filter)
        .child(text(title).font(if narrow { SMALL_11 } else { SMALL_MED }).color(if active { ink() } else { dim() }));
    if !narrow {
        b = b.child(
            text(count.to_string())
                .font(MONO_10)
                .color(if active { dim() } else { dim().alpha(0.7) }),
        );
    }
    b
}

fn game_row(state: &UiState, game: &GameEntry, narrow: bool) -> El {
    let selected = state.selected_id.as_deref() == Some(game.id.as_str());
    let checked = state.selected_ids.iter().any(|id| id == &game.id);
    let id = game.id.clone();
    let context_id = id.clone();
    let notes_badge = notes::notes_for(game.app_id).is_some();

    let art = art_box(state, game, 72.0, 34.0, 11.0);
    let mut badges = row().gap(6.0).items_center().child(widgets::state_chip(&game.compat.state));
    if notes_badge {
        badges = badges.child(
            icons::glyph(icons::MESSAGESQUARETEXT, 12.0, dim())
                .help("Community notes for this game"),
        );
    }
    if !narrow {
        badges = badges.child(
            text(library_label(game))
                .font(MICRO)
                .color(dim())
                .shrink()
                .truncate(),
        );
    }

    let mut name_line = row().w_full().gap(6.0).items_center();
    name_line = name_line.child(
        text(&game.name)
            .font(BODY_MED)
            .color(ink())
            .grow(1.0)
            .shrink()
            .truncate(),
    );
    if game.install.is_some() {
        name_line = name_line.child(
            el()
                .px(4.0)
                .h(13.0)
                .center()
                .radius(2.0)
                .border(1.0, accent().alpha(0.3))
                .child(
                    text("MOD")
                        .font(rune::tok::TextStyle::new(9.0, 400.0).mono().tracking(0.54))
                        .color(accent()),
                ),
        );
    }

    let accent_bar = el()
        .pin(Some(0.0), Some(4.0), None, Some(4.0))
        .w(2.0)
        .radius(1.0)
        .fill(if selected { accent() } else { rune::Color::TRANSPARENT });

    row()
        .key(format!("game-row-{}", game.id))
        .role("option")
        .label(game.name.clone())
        .focusable(true)
        .focus_selected(selected)
        .w_full()
        .items_center()
        .gap(10.0)
        .py(8.0)
        .pl(12.0)
        .pr(10.0)
        .fill(if selected || checked { elevated() } else { rune::Color::TRANSPARENT })
        .hover_fill(elevated().alpha(0.65))
        .on_press(move |s: &mut UiState, tx: &mut Tx| s.select_with_mods(&id, tx.mods()))
        .on_secondary_press(move |s: &mut UiState, press: PointerPress, tx: &mut Tx| {
            let id = context_id.clone();
            s.context_select(&id);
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
            tx.popup_menu(menu, press, move |s: &mut UiState, picked: Option<&str>, _tx: &mut Tx| {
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
        })
        .child(accent_bar)
        .child(art)
        .child(
            col()
                .grow(1.0)
                .shrink()
                .min_w(0.0)
                .gap(4.0)
                .child(name_line)
                .child(badges),
        )
}

fn art_box(state: &UiState, game: &GameEntry, width: f32, height: f32, font_size: f32) -> El {
    let mut art = el()
        .key(format!("art-{}", game.id))
        .w(width)
        .h(height)
        .shrink()
        .radius(3.0)
        .fill(elevated())
        .border(1.0, line());
    if let Some(image) = state.covers.get(&game.id).and_then(|slot| slot.image.as_ref()) {
        art = art.pixels_fit(image.pixels(), SurfaceFit::Fit);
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
        let stage = progress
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
                                    .child(text(stage).font(SMALL_11).color(muted()).grow(1.0).shrink().truncate())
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

    let wide = cx.window_size().0 - rail_w >= 768.0;
    let mut content = base.child(game_header(state, game, compact, wide));
    content = content.child(tab_bar(state, compact));
    match state.tab {
        WorkspaceTab::Overview => content.child(overview(state, cx, game, rail_w, compact)),
        WorkspaceTab::Settings => content.child(settings_view::view(state, cx, rail_w, game)),
        WorkspaceTab::Diagnostics => content.child(diagnostics_view::view(state, cx, rail_w, game)),
    }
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

fn game_header(state: &UiState, game: &GameEntry, compact: bool, wide: bool) -> El {
    let mut title_line = row().w_full().gap(8.0).items_center();
    title_line = title_line
        .child(text(&game.name).font(TITLE.tracking(-0.17)).color(ink()).shrink().truncate())
        .child(widgets::state_chip(&game.compat.state));
    if notes::notes_for(game.app_id).is_some() {
        title_line = title_line.child(
            icons::glyph(icons::MESSAGESQUARETEXT, 12.0, dim())
                .help("Community notes for this game"),
        );
    }
    if game.source == "manual" {
        title_line = title_line.child(
            text("manual")
                .font(TINY.mono())
                .color(dim())
                .px(5.0)
                .py(1.0)
                .radius(3.0)
                .border(1.0, line()),
        );
    }

    let mut meta = row().w_full().gap(8.0).items_center();
    meta = meta.child(
        text(if let Some(id) = game.app_id { format!("app {id}") } else { "no app id".to_string() })
            .font(BODY_12.mono())
            .color(dim()),
    );
    if compact {
        if let Some(size) = game.size_on_disk {
            meta = meta.child(widgets::vline()).child(text(format_gigabytes(Some(size))).font(BODY_12.mono()).color(dim()));
        }
    } else {
        meta = meta
            .child(widgets::vline())
            .child(
                text(middle_truncate(&game.install_dir, 64))
                    .font(BODY_12.mono())
                    .color(dim())
                    .truncate()
                    .shrink()
                    .help(game.install_dir.clone()),
            );
        if let Some(size) = game.size_on_disk {
            meta = meta.child(widgets::vline()).child(text(format_gigabytes(Some(size))).font(BODY_12.mono()).color(dim()));
        }
    }

    let mut primary_actions = row().gap(8.0).items_center();
    if game.exe_path.is_some() {
        primary_actions = primary_actions.child(
            widgets::button_with_icon("game-launch", "Launch", ButtonKind::Secondary, true, state.launching, Some(icons::glyph(icons::PLAY, 12.0, ink())))
                .on_press(|s: &mut UiState, _tx: &mut Tx| s.start_launch()),
        );
    }
    primary_actions = primary_actions.child(
        widgets::button_with_icon("game-folder", "Open folder", ButtonKind::Secondary, true, state.opening, Some(icons::glyph(icons::FOLDEROPEN, 12.0, ink())))
            .on_press(|s: &mut UiState, _tx: &mut Tx| s.start_open_folder()),
    );
    let mut mod_actions = row().gap(8.0).items_center();
    let install_ready = state.proxy_available() && state.install_busy.is_none() && !state.scanning;
    mod_actions = mod_actions.child(
        widgets::button_with_icon(
            "game-install",
            if game.install.is_none() { "Install" } else { "Update" },
            if game.install.is_none() { ButtonKind::Primary } else { ButtonKind::Secondary },
            true,
            !install_ready,
            Some(icons::glyph(icons::DOWNLOAD, 12.0, if game.install.is_none() { accent_ink() } else { ink() })),
        )
        .on_press(|s: &mut UiState, _tx: &mut Tx| s.request_install()),
    );
    if game.install.is_some() {
        mod_actions = mod_actions.child(
            widgets::button_with_icon(
                "game-undo",
                "Undo install",
                ButtonKind::Danger,
                true,
                state.install_busy.is_some() || state.scanning,
                Some(icons::glyph(icons::UNDO2, 12.0, danger())),
            )
            .on_press(|s: &mut UiState, _tx: &mut Tx| s.request_undo()),
        );
    }

    let inside = if compact {
        let mut name_line = col().w_full().gap(4.0).child(title_line);
        let _ = &mut name_line;
        col()
            .w_full()
            .px(10.0)
            .py(8.0)
            .gap(5.0)
            .child(name_line)
            .child(meta)
            .child(primary_actions)
            .child(mod_actions)
    } else {
        let (art_w, art_h) = if wide { (238.0, 111.0) } else { (176.0, 82.0) };
        let art = art_box(state, game, art_w, art_h, 19.0);
        col()
            .w_full()
            .px(16.0)
            .py(12.0)
            .gap(0.0)
            .child(
                row().w_full().gap(14.0).items_start().child(art).child(
                    col().grow(1.0).shrink().min_w(0.0).gap(0.0)
                        .child(title_line)
                        .child(el().h(6.0))
                        .child(meta)
                        .child(el().h(10.0))
                        .child(row().gap(8.0).items_center().child(primary_actions).child(mod_actions)),
                ),
            )
    };
    col()
        .key("game-header")
        .w_full()
        .child(inside)
        .child(hairline(line()).w_full())
}

fn tab_bar(state: &UiState, compact: bool) -> El {
    let tab = |id: WorkspaceTab, title: &'static str| {
        let active = state.tab == id;
        col()
            .key(format!("tab-{title}"))
            .role("tab")
            .label(title)
            .focusable(true)
            .press_on_return()
            .h_full()
            .justify_end()
            .gap(6.0)
            .on_press(move |s: &mut UiState, tx: &mut Tx| {
                s.tab = id;
                if id == WorkspaceTab::Diagnostics {
                    diagnostics_state::activate(s);
                }
                tx.instant();
            })
            .child(text(title).font(BODY_MED).color(if active { ink() } else { dim() }))
            .child(el().w_full().h(2.0).radius(1.0).fill(if active { accent() } else { rune::Color::TRANSPARENT }))
    };
    col()
        .key("workspace-tabs")
        .w_full()
        .child(
            row()
                .w_full()
                .h(36.0)
                .px(if compact { 10.0 } else { 16.0 })
                .gap(if compact { 12.0 } else { 16.0 })
                .child(tab(WorkspaceTab::Overview, "Overview"))
                .child(tab(WorkspaceTab::Settings, "Settings"))
                .child(tab(WorkspaceTab::Diagnostics, "Diagnostics")),
        )
        .child(hairline(line()).w_full())
}

fn overview(state: &UiState, cx: &mut Cx<UiState>, game: &GameEntry, rail_w: f32, compact: bool) -> El {
    let workspace_w = cx.window_size().0 - rail_w;
    let wide_container = workspace_w >= 760.0;
    let main_col = col().w_full().min_w(0.0).gap(12.0).child(frame_gen_section(state, game, compact, wide_container));

    let mut main_col = main_col;
    if let Some(notes_data) = notes::notes_for(game.app_id) {
        main_col = main_col.child(community_section(notes_data));
    }
    main_col = main_col.child(exe_section(state, game));
    let side = col().w_full().child(install_card(state, game));

    let two_col = workspace_w >= 768.0;
    let body = if two_col {
        row()
            .w_full()
            .items_start()
            .gap(12.0)
            .child(main_col.grow(1.0).shrink().min_w(0.0))
            .child(side.w(328.0))
    } else {
        col().w_full().gap(12.0).child(main_col).child(side)
    };

    col()
        .key("overview-scroll")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec { stick_bottom: false })
        .child(el().w_full().padding(if compact { 10.0 } else { 16.0 }).child(body))
}

fn frame_gen_section(state: &UiState, game: &GameEntry, compact: bool, wide_container: bool) -> El {
    let scene_path = matches!(
        game.compat.state.as_str(),
        "scene-feed" | "scene-candidate" | "vulkan-only" | "unsupported-32" | "unsupported-dx9"
    );
    let probes = if scene_path {
        vec![
            ("64-bit game", game.compat.bits == 64),
            ("DirectX 11 / 12 / Vulkan", game.compat.has_dx11 || game.compat.has_dx12 || game.compat.has_vulkan),
            ("Scene feed target", game.compat.state == "scene-feed"),
            ("Streamline runtime (RTX)", game.compat.has_streamline_folder),
        ]
    } else {
        vec![
            ("DLSS-G files", game.compat.has_frame_gen),
            ("Streamline", game.compat.has_streamline),
            ("Super Resolution", game.compat.has_super_res),
            ("OptiScaler", game.compat.has_opti_scaler),
            ("Vulkan", game.compat.has_vulkan),
        ]
    };
    let mut list = col().w_full();
    for (idx, (label, found)) in probes.iter().enumerate() {
        if idx > 0 {
            list = list.child(hairline(line().alpha(0.6)).w_full());
        }
        let mut probe_row = row()
                .w_full()
                .pt(if idx == 0 { 0.0 } else { 6.0 })
                .pb(6.0)
                .gap(8.0)
                .items_center()
                .child(if *found {
                    icons::glyph(icons::CHECK, 12.0, accent())
                } else {
                    icons::glyph(icons::MINUS, 12.0, dim())
                })
                .child(text(*label).font(BODY_12).color(ink()))
                .child(el().grow(1.0));
        if !compact {
            probe_row = probe_row.child(
                    text(if scene_path {
                        if *found { "supported" } else { "not detected" }
                    } else if *found {
                        "found beside the executable"
                    } else {
                        "not found"
                    })
                        .font(MICRO)
                        .color(dim()),
                );
        }
        list = list.child(probe_row);
    }

    let tier = game.compat.nvidia_tier;
    let tier_label = match tier {
        6 => "6X MFG",
        4 => "4X MFG",
        2 => "Frame Generation listed, no MFG override",
        _ => "not listed",
    };
    let (tier_icon, tier_color) = match tier {
        6 | 4 => (icons::CHECK, accent()),
        2 => (icons::CIRCLEDOT, muted()),
        _ => (icons::MINUS, dim()),
    };
    if !probes.is_empty() {
        list = list.child(hairline(line().alpha(0.6)).w_full());
    }
    let mut nvidia_row = row()
        .w_full()
        .pt(6.0)
        .pb(0.0)
        .gap(8.0)
        .items_center()
        .child(icons::glyph(tier_icon, 12.0, tier_color))
        .child(text("NVIDIA").font(BODY_12).color(ink()));
    if let Some(name) = &game.compat.nvidia_name {
        if name != &game.name && !compact && wide_container {
            nvidia_row = nvidia_row
                .help(format!("matched: {name}"))
                .child(
                    text(format!("matched: {name}"))
                        .font(rune::tok::TextStyle::new(10.0, 400.0))
                        .color(dim())
                        .truncate()
                        .shrink(),
                );
        }
    }
    nvidia_row = nvidia_row.child(el().grow(1.0)).child(
        text(tier_label)
            .font(MICRO)
            .color(if tier == 0 { dim() } else { muted() })
            .shrink(),
    );
    list = list.child(nvidia_row);

    if !game.compat.notes.is_empty() {
        let mut notes_col = col().w_full().gap(4.0);
        for note in &game.compat.notes {
            notes_col = notes_col.child(
                row()
                    .w_full()
                    .items_start()
                    .gap(6.0)
                    .child(el().pt(2.0).child(icons::glyph(icons::INFO, 12.0, dim())))
                    .child(text(note).font(SMALL).color(muted()).wrap().grow(1.0).shrink().min_w(0.0)),
            );
        }
        list = list
            .child(el().h(10.0))
            .child(hairline(line()).w_full())
            .child(el().w_full().pt(10.0).child(notes_col));
    }

    let fetched = state
        .scan
        .as_ref()
        .and_then(|scan| scan.nvidia_fetched_at);
    let nvidia_text = text(match fetched {
        Some(when) => format!("NVIDIA list {}", relative_time(when)),
        None => "NVIDIA list unavailable".to_string(),
    })
    .font(MICRO)
    .color(dim())
    .help(if fetched.is_none() { "no cached NVIDIA list" } else { "age of the cached NVIDIA list" });
    let aside = if wide_container && !compact {
        row()
            .items_center()
            .gap(8.0)
            .child(text("checked beside the executable").font(MICRO).color(dim()))
            .child(widgets::vline())
            .child(nvidia_text)
    } else {
        row().items_center().child(nvidia_text)
    };
    widgets::section(if scene_path { "Scene feed" } else { "Frame generation" }, Some(aside), list)
}

fn community_section(notes_data: &notes::GameNotes) -> El {
    let verdict_color = match notes_data.verdict.as_str() {
        "works" => accent(),
        "broken" => danger().alpha(0.8),
        _ => warn(),
    };
    let mut list = col().w_full().gap(6.0);
    for (index, note) in notes_data.notes.iter().enumerate() {
        let source = note.source.clone();
        let full = format!("{} source", note.text);
        let start = full.len() - "source".len();
        let link = Link::new(start..full.len(), source.clone())
            .href(source)
            .hover(LinkPaint::new().color(ink()).underline(line_strong()));
        let body = text(full)
            .key(format!("note-text-{index}"))
            .font(SMALL)
            .color(muted())
            .wrap()
            .grow(1.0)
            .shrink()
            .spans(vec![Span::new(start, start + "source".len())
                .color(dim())
                .underline(line_strong())])
            .link(link)
            .on_link(|_: &mut UiState, url: &str, tx: &mut Tx| {
                let _ = tx.open_url(url);
            });
        list = list.child(
            row()
                .w_full()
                .items_start()
                .gap(6.0)
                .child(el().pt(2.0).child(icons::glyph(icons::INFO, 12.0, dim())))
                .child(body),
        );
    }

    let issues = notes::issues_url().to_string();
    let curated = format!("Curated {}. Browse compatibility reports", notes::updated());
    let browse_start = curated.len() - "Browse compatibility reports".len();
    list = list
        .child(el().h(10.0))
        .child(hairline(line()).w_full())
        .child(
            el()
                .w_full()
                .pt(10.0)
                .child(
                    text(curated.clone())
                        .font(MICRO)
                        .color(dim())
                        .wrap()
                        .w_full()
                        .spans(vec![Span::new(browse_start, curated.len())
                            .underline(line_strong())])
                        .link(
                            Link::new(browse_start..curated.len(), issues.clone())
                                .href(issues)
                                .hover(LinkPaint::new().color(ink()).underline(line_strong())),
                        )
                        .on_link(|_: &mut UiState, url: &str, tx: &mut Tx| {
                            let _ = tx.open_url(url);
                        }),
                ),
        );

    widgets::section(
        "Community notes",
        Some(text(notes::verdict_label(&notes_data.verdict)).font(MICRO).color(verdict_color)),
        list,
    )
}

fn exe_section(state: &UiState, game: &GameEntry) -> El {
    let mut body = col().w_full().gap(0.0);
    let installed = game.install.is_some();
    if game.exe_candidates.is_empty() {
        body = body.child(
            text("No executable in this folder. Add the folder that holds the game exe, or set the exe again after the game is installed.")
                .font(SMALL)
                .color(dim())
                .wrap(),
        );
    } else {
        let mut list = col().w_full();
        for candidate in &game.exe_candidates {
            let selected = state.selected_exe.as_deref() == Some(candidate.path.as_str());
            let current = game.exe_path.as_deref() == Some(candidate.path.as_str());
            let path = candidate.path.clone();
            let marker = if selected {
                el().size(11.0, 11.0).radius(5.5).border(1.0, accent()).center().child(el().size(5.0, 5.0).radius(2.5).fill(accent()))
            } else {
                el().size(11.0, 11.0).radius(5.5).border(1.0, line_strong())
            };
            let mut top_line = row().gap(8.0).items_center();
            top_line = top_line
                .child(text(&candidate.name).font(BODY_12.mono()).color(ink()).truncate().shrink())
                .child(text(format_bytes(candidate.size_bytes)).font(MICRO.mono()).color(dim()));
            if current {
                top_line = top_line.child(
                    el()
                        .px(4.0)
                        .h(13.0)
                        .center()
                        .border(1.0, accent().alpha(0.3))
                        .radius(2.0)
                        .child(
                            text("CURRENT")
                                .font(rune::tok::TextStyle::new(9.0, 400.0).tracking(0.36))
                                .color(accent()),
                        ),
                );
            }
            list = list.child(
                row()
                    .key(format!("exe-{}", candidate.path))
                    .role("radio")
                    .label(candidate.name.clone())
                    .focusable(!installed)
                    .opacity(if installed { 0.55 } else { 1.0 })
                    .w_full()
                    .items_start()
                    .gap(10.0)
                    .px(6.0)
                    .py(6.0)
                    .radius(3.0)
                    .fill(if selected { hover() } else { rune::Color::TRANSPARENT })
                    .hover_fill(hover().alpha(0.5))
                    .on_press(move |s: &mut UiState| {
                        if !installed {
                            s.selected_exe = Some(path.clone());
                        }
                    })
                    .child(el().pt(3.0).child(marker))
                    .child(
                        col()
                            .grow(1.0)
                            .shrink()
                            .min_w(0.0)
                            .gap(2.0)
                            .child(top_line)
                            .child(
                                text(&candidate.path)
                                    .font(MICRO.mono())
                                    .color(dim())
                                    .truncate()
                                    .help(candidate.path.clone()),
                            ),
                    ),
            );
        }
        body = body.child(list);
        body = body.child(el().h(10.0));
        body = body.child(hairline(line()).w_full());
        body = body.child(el().h(10.0));
        let same = state.selected_exe.as_deref() == game.exe_path.as_deref();
        body = body.child(
            row()
                .w_full()
                .gap(8.0)
                .items_center()
                .child(
                    widgets::button("use-exe", "Use this exe", ButtonKind::Secondary, true, state.applying_exe || installed || same || state.selected_exe.is_none())
                        .on_press(|s: &mut UiState| s.apply_selected_exe()),
                )
                .child(text(if installed { "Undo the mod install before changing the executable." } else { "Sets the folder the mod installs into." }).font(MICRO).color(dim())),
        );
    }
    widgets::section(
        "Executable",
        Some(text(format!("{} found", game.exe_candidates.len())).font(MICRO).color(dim())),
        body,
    )
}

fn path_row(label: &str, value: &str) -> El {
    row()
        .w_full()
        .gap(8.0)
        .items_start()
        .child(
            text(label)
                .font(rune::tok::TextStyle::new(10.0, 400.0).tracking(0.4))
                .color(dim())
                .w(70.0)
                .shrink(),
        )
        .child(
            text(middle_truncate(value, 32))
                .font(MONO)
                .color(muted())
                .truncate()
                .shrink()
                .help(value.to_string()),
        )
}

fn field_label(label: &str) -> El {
    text(label.to_uppercase())
        .font(LABEL.tracking(0.44))
        .color(muted())
}

fn proxy_label(option: &ProxyOption) -> String {
    match option.state.as_str() {
        "ours" => format!("{} (installed)", option.name),
        "bink" => format!("{} (bink route)", option.name),
        _ => option.name.clone(),
    }
}

fn install_card(state: &UiState, game: &GameEntry) -> El {
    let install = game.install.as_ref();
    let mut body = col().w_full().gap(0.0);
    let data_dir = {
        let nested = Path::new(&game.work_dir).join(MOD_DATA_DIR);
        if nested.is_dir() {
            nested.to_string_lossy().to_string()
        } else {
            game.work_dir.clone()
        }
    };
    body = body.child(
        col()
            .w_full()
            .gap(4.0)
            .child(path_row("GAME FOLDER", &game.install_dir))
            .child(path_row("MOD FILES", &game.work_dir))
            .child(path_row("MOD DATA", &data_dir)),
    );
    if game.work_dir != game.install_dir {
        body = body
            .child(el().h(6.0))
            .child(
                text("The mod's files sit beside the executable, not in the game root.")
                    .font(SMALL_11)
                    .color(dim())
                    .wrap()
                    .w_full(),
            );
    }

    let info_body = if let Some(install) = install {
        let mut inside = col().w_full().gap(4.0);
        inside = inside.child(
            row()
                .w_full()
                .justify_between()
                .gap(8.0)
                .items_center()
                .child(text(&install.dll_name).font(BODY.mono()).color(ink()))
                .child(text(relative_time(install.installed_at)).font(MICRO).color(dim())),
        );
        let mut meta = row().w_full().gap(12.0).items_center();
        meta = meta.child(
            text(install.version.clone().unwrap_or_else(|| "version unknown".to_string()))
                .font(MICRO.mono())
                .color(dim()),
        );
        if let Some(backup) = &install.bink_backup {
            meta = meta.child(
                text(format!("backup {backup}"))
                    .font(MICRO.mono())
                    .color(dim()),
            );
        }
        inside = inside.child(meta);
        if let Some(previous) = &install.previous {
            inside = inside
                .child(hairline(line().alpha(0.7)).w_full())
                .child(
                    text(format!(
                        "previous build kept: {}",
                        previous.version.clone().unwrap_or_else(|| "unknown version".to_string())
                    ))
                    .font(MICRO)
                    .color(dim())
                    .wrap()
                    .w_full()
                    .help(previous.path.clone()),
                );
        }
        inside
    } else {
        col().w_full().child(
            text("Not installed. The proxy DLL goes beside the game executable shown above.")
                .font(SMALL)
                .color(dim())
                .wrap()
                .w_full(),
        )
    };
    body = body.child(el().h(12.0)).child(
        el().w_full()
            .px(10.0)
            .py(8.0)
            .radius(5.0)
            .border(1.0, line())
            .fill(bg().alpha(0.6))
            .child(info_body),
    );

    if let (Some(install), Some(release)) = (install, &state.release) {
        if install
            .version
            .as_deref()
            .is_some_and(|version| version != release.tag)
        {
            body = body.child(el().h(8.0)).child(widgets::callout(
                Tone::Warn,
                text(format!(
                    "Update available: {} is installed, {} is the current release.",
                    install.version.clone().unwrap_or_default(),
                    release.tag
                ))
                .font(SMALL)
                .color(muted())
                .wrap()
                .w_full(),
            ));
        }
    }

    let selected = state
        .proxy_options
        .iter()
        .find(|option| option.name == state.dll_name);
    let selected_bink_name = selected.and_then(|option| {
        (option.state == "bink").then(|| option.name.clone())
    });
    let no_options =
        !state.proxy_loading && state.proxy_error.is_none() && state.proxy_options.is_empty();
    let mut proxy_block = col().w_full().gap(0.0).child(field_label("Proxy DLL"));
    if let Some(error) = &state.proxy_error {
        proxy_block = proxy_block.child(el().h(6.0)).child(widgets::callout(
                Tone::Danger,
                text(format!("Could not read the available proxy names: {error}"))
                    .font(SMALL)
                    .color(muted())
                    .wrap()
                    .w_full(),
            ));
    } else if no_options {
        proxy_block = proxy_block.child(el().h(6.0)).child(widgets::callout(
                Tone::Danger,
                text("Every supported proxy name is already used in this folder.")
                    .font(SMALL)
                    .color(muted())
                    .wrap()
                    .w_full(),
            ));
    } else {
        let label = selected
            .map(proxy_label)
            .unwrap_or_else(|| state.dll_name.clone());
        let display = if label.is_empty() {
            if state.proxy_loading {
                "Reading proxy names...".to_string()
            } else {
                "No proxy selected".to_string()
            }
        } else {
            label
        };
        let disabled = state.proxy_loading || state.install_busy.is_some();
        let mut trigger = el()
            .key("proxy-trigger")
            .role("button")
            .label(format!("Proxy DLL: {display}"))
            .focusable(!disabled)
            .press_on_return()
            .w_full()
            .h(32.0)
            .px(8.0)
            .gap(8.0)
            .items_center()
            .radius(5.0)
            .fill(elevated())
            .border(1.0, line())
            .on_press(|s: &mut UiState, _tx: &mut Tx| s.proxy_menu_open = !s.proxy_menu_open)
            .child(
                text(display)
                    .font(BODY)
                    .color(ink())
                    .grow(1.0)
                    .shrink()
                    .truncate(),
            )
            .child(icons::glyph(icons::CHEVRONDOWN, 13.0, dim()));
        if disabled {
            trigger = trigger.disabled(true).opacity(0.45);
        }
        proxy_block = proxy_block.child(el().h(6.0)).child(trigger);

        if let Some(bink) = selected_bink_name {
            let hooked = format!(
                "{}Hooked.dll",
                bink.trim_end_matches(".dll").trim_end_matches(".DLL")
            );
            proxy_block = proxy_block.child(el().h(6.0)).child(
                text(format!(
                    "The game's own {bink} is moved to {hooked} and the mod loads it back, so video keeps working. Undo puts it back."
                ))
                .font(SMALL_11)
                .color(dim())
                .wrap()
                .w_full(),
            );
        } else if !state.proxy_loading {
            proxy_block = proxy_block.child(el().h(6.0)).child(
                text("Names the game already ships are not offered.")
                    .font(SMALL_11)
                    .color(dim())
                    .wrap()
                    .w_full(),
            );
        }
    }
    body = body.child(el().h(12.0)).child(proxy_block);

    body = body
        .child(el().h(12.0))
        .child(hairline(line()).w_full())
        .child(el().w_full().pt(10.0).child(
            text("Only one copy of the mod goes into a folder, and it must not replace a DLL the game ships itself. The proxy name above is how you avoid that.")
            .font(SMALL_11)
            .color(dim())
            .wrap()
            .w_full(),
        ));
    if let Some(error) = &state.install_error {
        body = body.child(el().h(8.0)).child(widgets::callout(
            Tone::Danger,
            text(error.clone()).font(SMALL).color(muted()).wrap().w_full(),
        ));
    }

    let install_disabled = !state.proxy_available() || state.install_busy.is_some() || state.scanning;
    let gpu_rtx = state.scan.as_ref().is_some_and(|scan| scan.gpu.max_multiplier > 0);
    let needs_scene_runtime = gpu_rtx
        && !game.compat.has_frame_gen
        && !game.compat.has_streamline
        && !game.compat.has_streamline_folder
        && matches!(game.compat.state.as_str(), "scene-feed" | "scene-candidate");
    if needs_scene_runtime {
        let enabled = state.install_streamline;
        let check = el()
            .key("install-streamline-mark")
            .size(15.0, 15.0)
            .center()
            .radius(3.0)
            .border(1.0, if enabled { accent() } else { line_strong() })
            .fill(if enabled { accent() } else { rune::Color::TRANSPARENT })
            .child(if enabled { icons::glyph(icons::CHECK, 10.0, accent_ink()) } else { el() });
        body = body.child(el().h(10.0)).child(
            row()
                .key("install-streamline-toggle")
                .role("checkbox")
                .label("Include Streamline runtime for games without DLSS")
                .checked(enabled)
                .focusable(true)
                .press_on_return()
                .w_full()
                .items_start()
                .gap(8.0)
                .on_press(|s: &mut UiState, _tx: &mut Tx| {
                    s.install_streamline = !s.install_streamline;
                })
                .child(el().pt(1.0).child(check))
                .child(
                    col()
                        .grow(1.0)
                        .shrink()
                        .gap(2.0)
                        .child(text("Include Streamline runtime").font(BODY_12).color(ink()))
                        .child(
                            text("Copies RTXMFG-Streamline from the mod download into the mod folder. Needed for the DLSS scene feed on RTX cards; AMD and Intel cards use XeMFG instead. Changes apply at the next game start.")
                                .font(SMALL_11)
                                .color(dim())
                                .wrap()
                                .w_full(),
                        ),
                ),
        );
    } else if game.compat.has_streamline_folder {
        body = body.child(el().h(8.0)).child(
            row().gap(6.0).items_center()
                .child(icons::glyph(icons::CHECK, 12.0, accent()))
                .child(text(if install.is_some_and(|info| info.streamline) { "Streamline runtime managed by the app" } else { "Streamline runtime present" }).font(SMALL_11).color(muted())),
        );
    }
    let mut buttons = row().w_full().gap(8.0).items_center().child(
        widgets::button_with_icon(
            "install-card-install",
            if install.is_none() { "Install" } else { "Update" },
            ButtonKind::Secondary,
            true,
            install_disabled,
            Some(icons::glyph(icons::DOWNLOAD, 12.0, ink())),
        )
        .on_press(|s: &mut UiState, _tx: &mut Tx| s.request_install()),
    );
    if install.is_some() {
        buttons = buttons.child(
            widgets::button_with_icon(
                "install-card-undo",
                "Undo install",
                ButtonKind::Danger,
                true,
                state.install_busy.is_some() || state.scanning,
                Some(icons::glyph(icons::UNDO2, 12.0, danger())),
            )
            .on_press(|s: &mut UiState, _tx: &mut Tx| s.request_undo()),
        );
    }
    body = body.child(el().h(12.0)).child(buttons);

    let aside = text(match install {
        Some(install) => install.version.clone().unwrap_or_else(|| "version unknown".to_string()),
        None => "not installed".to_string(),
    })
    .font(MICRO.mono())
    .color(dim());
    widgets::section("Mod install", Some(aside), body)
}

fn proxy_menu(state: &UiState) -> El {
    let mut menu = col()
        .key("proxy-menu")
        .w(300.0)
        .padding(4.0)
        .gap(2.0)
        .radius(6.0)
        .fill(elevated())
        .border(1.0, line_strong())
        .anchored("proxy-trigger", Side::Bottom, Align::Start, 4.0);
    for option in &state.proxy_options {
        let active = option.name == state.dll_name;
        let name = option.name.clone();
        menu = menu.child(
            row()
                .key(format!("proxy-option-{}", option.name))
                .role("menuitemradio")
                .label(proxy_label(option))
                .focusable(true)
                .w_full()
                .h(28.0)
                .px(8.0)
                .gap(6.0)
                .items_center()
                .radius(4.0)
                .fill(if active { hover() } else { rune::Color::TRANSPARENT })
                .hover_fill(hover())
                .on_press(move |s: &mut UiState, _tx: &mut Tx| {
                    s.dll_name = name.clone();
                    s.proxy_menu_open = false;
                })
                .child(if active {
                    icons::glyph(icons::CHECK, 12.0, accent())
                } else {
                    el().size(12.0, 12.0)
                })
                .child(text(proxy_label(option)).font(SMALL).color(ink())),
        );
    }
    menu
}

fn dialog_line(parts: Vec<(String, bool)>) -> El {
    let mut full = String::new();
    let mut spans = Vec::new();
    for (piece, mono) in parts {
        let start = full.len();
        full.push_str(&piece);
        if mono {
            spans.push(Span::new(start, full.len()).mono().size(11.5).color(ink()));
        }
    }
    let mut line = text(full)
        .font(BODY_12.lh(19.5))
        .color(muted())
        .wrap()
        .w_full();
    if !spans.is_empty() {
        line = line.spans(spans);
    }
    line
}

fn install_dialog(state: &UiState, height: f32) -> El {
    let mode = state.install_dialog;
    let Some(game) = state.selected_game() else {
        return el().key("install-dialog-missing");
    };
    let busy = state.install_busy.is_some();
    let install = game.install.as_ref();
    let title = if mode == InstallDialogMode::Undo {
        "Undo the mod install"
    } else {
        "Replace the installed mod"
    };
    let mut content = col()
        .w_full()
        .px(14.0)
        .py(12.0)
        .gap(10.0)
        .max_h((height - 138.0).max(80.0))
        .scroll(ScrollSpec { stick_bottom: false });
    if install.is_none() {
        content = content.child(text("This game has no mod installed.").font(BODY_12.lh(19.5)).color(muted()));
    } else {
        let install = install.unwrap();
        if mode == InstallDialogMode::Undo {
            content = content.child(dialog_line(vec![
                ("Removes ".to_string(), false),
                (install.dll_name.clone(), true),
                (" from ".to_string(), false),
                (game.work_dir.clone(), true),
                (".".to_string(), false),
            ]));
            if let Some(backup) = &install.bink_backup {
                content = content.child(dialog_line(vec![
                    ("Restores the game's own ".to_string(), false),
                    (install.dll_name.clone(), true),
                    (" from its backup ".to_string(), false),
                    (backup.clone(), true),
                    (".".to_string(), false),
                ]));
            }
            if let Some(previous) = &install.previous {
                content = content.child(dialog_line(vec![
                    ("Restores the older mod build ".to_string(), false),
                    (
                        previous
                            .version
                            .clone()
                            .unwrap_or_else(|| "unknown version".to_string()),
                        true,
                    ),
                    (" that was kept aside.".to_string(), false),
                ]));
            }
            if install.streamline {
                content = content.child(dialog_line(vec![
                    ("Removes the ".to_string(), false),
                    ("RTXMFG-Streamline".to_string(), true),
                    (" runtime that this app added.".to_string(), false),
                ]));
            }
            content = content.child(dialog_line(vec![
                ("Leaves the mod's settings files (".to_string(), false),
                ("RTXMFG-Universal.json".to_string(), true),
                (", ".to_string(), false),
                ("RTX40MFG-UI.ini".to_string(), true),
                (") and the log files in place.".to_string(), false),
            ]));
        } else {
            content = content.child(dialog_line(vec![
                ("Removes the current ".to_string(), false),
                (install.dll_name.clone(), true),
                (" from ".to_string(), false),
                (game.work_dir.clone(), true),
                (" and keeps it aside for undo.".to_string(), false),
            ]));
            let suffix = match state.release.as_ref().map(|release| release.tag.as_str()) {
                Some(tag) => format!(" ({tag})."),
                None => ".".to_string(),
            };
            content = content.child(dialog_line(vec![
                ("Writes ".to_string(), false),
                (state.dll_name.clone(), true),
                (" in its place".to_string(), false),
                (suffix, false),
            ]));
            content = content.child(dialog_line(vec![
                ("Leaves the mod's settings files (".to_string(), false),
                ("RTXMFG-Universal.json".to_string(), true),
                (", ".to_string(), false),
                ("RTX40MFG-UI.ini".to_string(), true),
                (") and the log files in place.".to_string(), false),
            ]));
        }
    }
    let confirm_label = if mode == InstallDialogMode::Undo { "Undo install" } else { "Replace" };
    let confirm_kind = if mode == InstallDialogMode::Undo { ButtonKind::Danger } else { ButtonKind::Primary };
    let footer = row()
        .w_full()
        .justify_end()
        .gap(8.0)
        .px(14.0)
        .py(10.0)
        .child(
            widgets::button("install-dialog-cancel", "Cancel", ButtonKind::Ghost, true, busy)
                .autofocus()
                .on_press(|s: &mut UiState, _tx: &mut Tx| s.cancel_install_dialog()),
        )
        .child(
            widgets::button("install-dialog-confirm", confirm_label, confirm_kind, true, busy)
                .on_press(|s: &mut UiState, _tx: &mut Tx| match s.install_dialog {
                    InstallDialogMode::Replace => s.start_install(),
                    InstallDialogMode::Undo => s.start_undo(),
                    InstallDialogMode::None => {}
                }),
        );
    let focus_back = if mode == InstallDialogMode::Undo { "game-undo" } else { "game-install" };
    let panel = col()
        .key("install-dialog")
        .w(470.0)
        .radius(6.0)
        .fill(elevated())
        .border(1.0, line_strong())
        .modal_tx(true, |s: &mut UiState, _: &mut Tx| s.cancel_install_dialog())
        .on_escape(|s: &mut UiState, _: &mut Tx| s.cancel_install_dialog())
        .focus_return(focus_back)
        .child(
            row()
                .w_full()
                .h(40.0)
                .px(14.0)
                .items_center()
                .justify_between()
                .child(
                    text(title)
                        .font(rune::tok::TextStyle::new(13.0, 600.0).tracking(-0.13))
                        .color(ink()),
                )
                .child(
                    el().key("install-dialog-close")
                        .role("button")
                        .label("Close")
                        .focusable(!busy)
                        .size(24.0, 24.0)
                        .center()
                        .radius(4.0)
                        .hover_fill(hover())
                        .disabled(busy)
                        .on_press(|s: &mut UiState, _tx: &mut Tx| s.cancel_install_dialog())
                        .child(icons::glyph(icons::X, 13.0, dim())),
                ),
        )
        .child(hairline(line()).w_full())
        .child(content)
        .child(hairline(line()).w_full())
        .child(footer);
    el().key("install-backdrop")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .center()
        .fill(bg().alpha(0.85))
        .child(panel)
}

fn footer(state: &UiState, compact: bool) -> El {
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
    let mut left = row().gap(8.0).items_center().child(icons::glyph(icons::CPU, 11.0, dim()));
    let gpu_text = text(gpu.map(|gpu| gpu.name.clone()).unwrap_or_else(|| "Detecting GPU".to_string()))
        .font(SMALL_11)
        .color(muted())
        .truncate();
    if compact {
        left = left.grow(1.0).shrink().child(gpu_text.grow(1.0).shrink());
    } else {
        left = left.child(gpu_text);
        if let Some(family) = family {
            left = left.child(widgets::vline()).child(text(family).font(SMALL_11).color(dim()));
        }
        if let Some(gpu) = gpu {
            if gpu.max_multiplier > 1 {
                left = left.child(widgets::vline()).child(text(format!("max {}x", gpu.max_multiplier)).font(SMALL_11.mono()).color(dim()));
            }
        }
        left = left.child(widgets::vline()).child(text(format!("cached {cached}")).font(SMALL_11).color(dim()));
    }

    row()
        .w_full()
        .h(32.0)
        .px(if compact { 8.0 } else { 16.0 })
        .items_center()
        .gap(8.0)
        .child(left)
        .child(if compact { el().w(0.0) } else { el().grow(1.0) })
        .child(
            row()
                .gap(12.0)
                .items_center()
                .child(
                    text("Releases")
                        .key("footer-releases")
                        .font(SMALL_11)
                        .color(dim())
                        .link(
                            Link::new(0.."Releases".len(), releases_url.clone())
                                .href(releases_url)
                                .hover(LinkPaint::new().color(ink()).underline(line_strong())),
                        )
                        .on_link(|_: &mut UiState, url: &str, tx: &mut Tx| {
                            let _ = tx.open_url(url);
                        }),
                )
                .child(
                    text("Source")
                        .key("footer-source")
                        .font(SMALL_11)
                        .color(dim())
                        .link(
                            Link::new(
                                0.."Source".len(),
                                "https://github.com/dashdogy/MFG-Unlocker".to_string(),
                            )
                            .hover(LinkPaint::new().color(ink()).underline(line_strong())),
                        )
                        .on_link(|_: &mut UiState, url: &str, tx: &mut Tx| {
                            let _ = tx.open_url(url);
                        }),
                ),
        )
}
