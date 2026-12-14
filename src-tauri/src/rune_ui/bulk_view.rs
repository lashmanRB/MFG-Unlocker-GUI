use rune::{El, PopupMenu, ScrollSpec, Tx, col, el, hairline, row, text};

use super::bulk_state::{self, BulkMode, BulkPhase, RowStatus};
use super::icons;
use super::state::UiState;
use super::theme::*;
use super::widgets::{self, ButtonKind, Tone};

const PROXY_KEYS: &[&str] = &[
    "bulk-proxy-0", "bulk-proxy-1", "bulk-proxy-2", "bulk-proxy-3", "bulk-proxy-4",
    "bulk-proxy-5", "bulk-proxy-6", "bulk-proxy-7", "bulk-proxy-8", "bulk-proxy-9",
    "bulk-proxy-10", "bulk-proxy-11", "bulk-proxy-12", "bulk-proxy-13", "bulk-proxy-14",
    "bulk-proxy-15", "bulk-proxy-16", "bulk-proxy-17", "bulk-proxy-18", "bulk-proxy-19",
];

fn proxy_key(index: usize) -> &'static str {
    PROXY_KEYS.get(index).copied().unwrap_or("bulk-proxy-more")
}

fn status_text(row: &bulk_state::BulkRow, mode: BulkMode) -> (String, rune::Color) {
    match row.status {
        RowStatus::Pending => {
            if mode == BulkMode::Install {
                if row.choice.is_empty() {
                    ("no free proxy name".into(), danger())
                } else {
                    ("waiting".into(), dim())
                }
            } else {
                (String::new(), dim())
            }
        }
        RowStatus::Running => ("installing".into(), muted()),
        RowStatus::Ok => {
            if mode == BulkMode::Uninstall {
                (row.outcome.clone(), accent())
            } else {
                ("installed".into(), accent())
            }
        }
        RowStatus::Failed => (row.message.clone().unwrap_or_else(|| "failed".into()), danger()),
    }
}

fn summary(state: &UiState, row_count: usize) -> Option<El> {
    let bulk = state.bulk.as_ref()?;
    if bulk.phase != BulkPhase::Done {
        return None;
    }
    let ok = bulk.rows.iter().filter(|row| row.status == RowStatus::Ok).count();
    let failed = bulk.rows.iter().filter(|row| row.status == RowStatus::Failed).count();
    let text_line = if bulk.mode == BulkMode::Install {
        format!(
            "{} of {} installed{}.",
            ok,
            row_count,
            if failed > 0 { format!(", {failed} failed") } else { String::new() }
        )
    } else {
        format!(
            "{} of {} undone{}.",
            ok,
            row_count,
            if failed > 0 { format!(", {failed} failed") } else { String::new() }
        )
    };
    Some(widgets::callout(
        if failed == 0 { Tone::Info } else { Tone::Warn },
        text(text_line).font(SMALL).color(muted()).wrap().w_full(),
    ))
}

pub fn dialog(state: &UiState, max_width: f32, height: f32) -> El {
    let Some(bulk) = &state.bulk else {
        return el().key("bulk-dialog-missing");
    };
    let running = bulk.phase == BulkPhase::Running;
    let title = match (bulk.mode, bulk.phase) {
        (BulkMode::Install, BulkPhase::Done) => "Bulk install finished".to_string(),
        (BulkMode::Uninstall, BulkPhase::Done) => "Bulk uninstall finished".to_string(),
        (BulkMode::Install, _) => format!(
            "Install the mod in {} {}",
            bulk.rows.len(),
            if bulk.rows.len() == 1 { "game" } else { "games" }
        ),
        (BulkMode::Uninstall, _) => format!(
            "Remove the mod from {} {}",
            bulk.rows.len(),
            if bulk.rows.len() == 1 { "game" } else { "games" }
        ),
    };

    let mut body = col()
        .w_full()
        .px(14.0)
        .py(12.0)
        .gap(10.0)
        .max_h((height - 138.0).max(80.0))
        .scroll(ScrollSpec { stick_bottom: false });
    if bulk.phase == BulkPhase::Names || bulk.phase == BulkPhase::LoadingNames {
        body = body.child(
            text("A game only loads the mod under a name it asks Windows for, so every row picks the first free one. Change a name only when the game already loads something else.")
                .font(SMALL)
                .color(muted())
                .wrap()
                .w_full(),
        );
    }
    if bulk.phase == BulkPhase::Confirm {
        body = body.child(
            text("Closes on the mod files only: the DLL is removed, a game's own Bink DLL gets its name back, and any build kept aside for undo is restored. Settings files stay where they are.")
                .font(SMALL)
                .color(muted())
                .wrap()
                .w_full(),
        );
    }
    if let Some(summary) = summary(state, bulk.rows.len()) {
        body = body.child(summary);
    }
    if bulk.phase == BulkPhase::LoadingNames {
        body = body.child(text("Reading the game folders...").font(SMALL).color(dim()));
    } else {
        let mut list = col().w_full().radius(5.0).border(1.0, line()).fill(bg().alpha(0.4));
        for (index, row_data) in bulk.rows.iter().enumerate() {
            let mut row_line = row().w_full().gap(12.0).items_center().px(12.0).py(8.0);
            let mut name_col = col().grow(1.0).shrink().min_w(0.0).gap(2.0)
                .child(text(row_data.name.clone()).font(SMALL).color(ink()).truncate());
            if bulk.mode == BulkMode::Uninstall && !row_data.subtitle.is_empty() {
                name_col = name_col.child(text(row_data.subtitle.clone()).font(MICRO).color(dim()).truncate());
            } else if let Some(message) = &row_data.message {
                if row_data.names.is_empty() && matches!(bulk.phase, BulkPhase::Names | BulkPhase::LoadingNames) {
                    name_col = name_col.child(text(message.clone()).font(MICRO).color(danger()).truncate());
                }
            }
            row_line = row_line.child(name_col);

            if bulk.phase == BulkPhase::Names && bulk.mode == BulkMode::Install {
                if row_data.names.is_empty() {
                    row_line = row_line.child(text("no free proxy name").font(SMALL).color(danger()));
                } else {
                    let option = row_data.names.iter().find(|option| option.name == row_data.choice);
                    let display = option
                        .map(|option| format!("{}{}", option.name, bulk_state::proxy_suffix(option)))
                        .unwrap_or_else(|| row_data.choice.clone());
                    let key = proxy_key(index);
                    let choose_index = index;
                    row_line = row_line.child(
                        el()
                            .key(key)
                            .role("button")
                            .label(format!("Proxy name for {}", row_data.name))
                            .focusable(true)
                            .press_on_return()
                            .w(150.0)
                            .h(28.0)
                            .px(6.0)
                            .gap(4.0)
                            .items_center()
                            .radius(4.0)
                            .fill(elevated())
                            .border(1.0, line())
                            .on_press(move |s: &mut UiState, tx: &mut Tx| {
                                let Some(bulk) = &s.bulk else { return };
                                let Some(row) = bulk.rows.get(choose_index) else { return };
                                let options: Vec<(String, String)> = row
                                    .names
                                    .iter()
                                    .map(|option| {
                                        (
                                            option.name.clone(),
                                            format!("{}{}", option.name, bulk_state::proxy_suffix(option)),
                                        )
                                    })
                                    .collect();
                                let current = row.choice.clone();
                                let menu = PopupMenu::picker(options, &current);
                                tx.popup_menu(menu, key, move |s: &mut UiState, picked: Option<&str>, _tx: &mut Tx| {
                                    if let Some(name) = picked {
                                        bulk_state::set_choice(s, choose_index, name.to_string());
                                    }
                                });
                            })
                            .child(text(display).font(MONO).color(ink()).grow(1.0).shrink().truncate())
                            .child(icons::glyph(icons::CHEVRONDOWN, 12.0, dim())),
                    );
                }
            } else if !matches!(bulk.phase, BulkPhase::Confirm) {
                let (status, color) = status_text(row_data, bulk.mode);
                if !status.is_empty() {
                    let mut status_el = text(status)
                        .max_w(220.0)
                        .font(MICRO.mono())
                        .color(color)
                        .truncate();
                    if let Some(message) = &row_data.message {
                        status_el = status_el.help(message.clone());
                    }
                    row_line = row_line.child(status_el);
                }
            }
            list = list.child(row_line);
            if index + 1 < bulk.rows.len() {
                list = list.child(hairline(line()).w_full());
            }
        }
        let list = col()
            .key("bulk-rows")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec { stick_bottom: false })
            .child(list);
        body = body.child(el().w_full().max_h(300.0).child(list));
    }
    if bulk.phase == BulkPhase::Names {
        body = body.child(
            text("Games that already have the mod are not in this list, and a game missing a free proxy name is skipped.")
                .font(MICRO)
                .color(dim())
                .wrap()
                .w_full(),
        );
    }
    if bulk.phase == BulkPhase::Confirm {
        body = body.child(
            text("The game has to be closed for a file to move. A game that is still running reports its error here and the rest carry on.")
                .font(MICRO)
                .color(dim())
                .wrap()
                .w_full(),
        );
    }

    let ready = bulk.rows.iter().filter(|row| !row.choice.is_empty()).count();
    let n = bulk.rows.len();
    let mut footer = row().w_full().justify_end().gap(8.0).px(14.0).py(10.0);
    match bulk.phase {
        BulkPhase::LoadingNames | BulkPhase::Names => {
            footer = footer.child(
                widgets::button("bulk-cancel", "Cancel", ButtonKind::Ghost, true, false)
                    .on_press(|s: &mut UiState, _tx: &mut Tx| bulk_state::close(s)),
            );
            footer = footer.child(
                widgets::button(
                    "bulk-install-start",
                    format!("Install {ready}"),
                    ButtonKind::Secondary,
                    true,
                    bulk.phase == BulkPhase::LoadingNames || ready == 0,
                )
                .on_press(|s: &mut UiState, _tx: &mut Tx| bulk_state::start_run(s)),
            );
        }
        BulkPhase::Confirm => {
            footer = footer.child(
                widgets::button("bulk-cancel", "Cancel", ButtonKind::Ghost, true, false)
                    .on_press(|s: &mut UiState, _tx: &mut Tx| bulk_state::close(s)),
            );
            footer = footer.child(
                widgets::button(
                    "bulk-uninstall-start",
                    format!("Undo {n} install{}", if n == 1 { "" } else { "s" }),
                    ButtonKind::Danger,
                    true,
                    false,
                )
                .on_press(|s: &mut UiState, _tx: &mut Tx| bulk_state::start_run(s)),
            );
        }
        BulkPhase::Running => {
            footer = footer.child(widgets::button("bulk-working", "Working", ButtonKind::Secondary, true, true));
        }
        BulkPhase::Done => {
            footer = footer.child(
                widgets::button("bulk-close", "Close", ButtonKind::Secondary, true, false)
                    .on_press(|s: &mut UiState, _tx: &mut Tx| bulk_state::close(s)),
            );
        }
    }

    let first_id = bulk.rows.first().map(|row| row.game_id.clone()).unwrap_or_default();
    let panel = col()
        .key("bulk-dialog")
        .w(max_width.min(620.0))
        .radius(6.0)
        .fill(elevated())
        .border(1.0, line_strong())
        .modal_tx(true, |s: &mut UiState, _: &mut Tx| bulk_state::close(s))
        .on_escape(|s: &mut UiState, _: &mut Tx| bulk_state::close(s))
        .focus_return(format!("game-row-{first_id}"))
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
                    el().key("bulk-close-x")
                        .role("button")
                        .label("Close")
                        .focusable(!running)
                        .size(24.0, 24.0)
                        .center()
                        .radius(4.0)
                        .hover_fill(hover())
                        .disabled(running)
                        .on_press(|s: &mut UiState, _tx: &mut Tx| bulk_state::close(s))
                        .child(icons::glyph(icons::X, 13.0, dim())),
                ),
        )
        .child(hairline(line()).w_full())
        .child(body)
        .child(hairline(line()).w_full())
        .child(footer);
    el().key("bulk-backdrop")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .center()
        .fill(bg().alpha(0.85))
        .child(panel)
}
