use rune::{Cx, El, ScrollSpec, Tx, col, el, hairline, row, text};

use crate::model::{GameEntry, StatusSummary};

use super::diagnostics_state;
use super::format::{format_bytes, middle_truncate, relative_time};
use super::icons;
use super::state::UiState;
use super::theme::*;
use super::widgets::{self, ButtonKind, Tone};

fn badge(label: &str, fg: rune::Color, border: rune::Color, fill: rune::Color) -> El {
    row()
        .gap(6.0)
        .items_center()
        .px(8.0)
        .py(2.0)
        .radius(10.0)
        .border(1.0, border)
        .fill(fill)
        .child(el().size(6.0, 6.0).radius(3.0).fill(fg))
        .child(text(label).font(MICRO).color(fg))
}

fn stat(label: &str, value: String, hint: Option<String>, warning: bool) -> El {
    let shown = value.clone();
    let mut c = col()
        .min_w(0.0)
        .gap(2.0)
        .child(text(label.to_uppercase()).font(LABEL.tracking(0.44)).color(dim()))
        .child(
            text(value)
                .font(rune::tok::TextStyle::new(13.0, 400.0).mono())
                .color(if warning { warn() } else { ink() })
                .truncate()
                .help(shown),
        );
    if let Some(hint) = hint {
        c = c.child(text(hint).font(MICRO).color(dim()).wrap());
    }
    c
}

fn runtime_item(label: &str, value: String, warning: bool) -> El {
    col().min_w(108.0).gap(2.0)
        .child(
            text(label.to_uppercase())
                .font(rune::tok::TextStyle::new(10.0, 400.0).tracking(0.4))
                .color(dim()),
        )
        .child(text(value).font(SMALL.mono()).color(if warning { warn() } else { muted() }))
}

fn grid(two: bool, cols: usize, items: Vec<El>) -> El {
    let cols = if two { cols } else { cols.min(2) };
    let mut out = col().w_full().gap(12.0);
    for chunk in items.chunks(cols) {
        let mut line = row().w_full().gap(16.0).items_start();
        for item in chunk.iter().cloned() {
            line = line.child(item.grow(1.0).shrink().min_w(0.0));
        }
        out = out.child(line);
    }
    out
}

fn heartbeat_label(age: u64, protocol: u32) -> (&'static str, rune::Color, rune::Color, rune::Color) {
    let stale = if protocol >= 41 { 45 } else { 5 };
    let dead = if protocol >= 41 { 90 } else { 30 };
    if age < stale {
        ("live", accent(), accent().alpha(0.3), accent().alpha(0.1))
    } else if age < dead {
        ("stale", warn(), warn().alpha(0.3), warn().alpha(0.1))
    } else {
        ("not running", dim(), line(), hover())
    }
}

fn graphics_api_name(value: u32) -> String {
    match value {
        0 => "unknown".into(),
        1 => "DirectX 12".into(),
        2 => "Vulkan".into(),
        other => format!("code {other}"),
    }
}

fn gpu_family_name(value: u32) -> &'static str {
    match value {
        1 => "Ada",
        2 => "Ampere",
        3 => "conflict",
        4 => "Turing",
        5 => "Blackwell",
        _ => "unknown",
    }
}

fn nvidia_tier_name(value: u32) -> String {
    match value {
        0 => "unknown".into(),
        2 => "FG, no MFG override".into(),
        4 => "MFG 4x published".into(),
        6 => "MFG 6x published".into(),
        other => format!("tier {other}"),
    }
}

fn latency_state_name(state: u32) -> String {
    match state {
        0 => "off".into(),
        1 => "measuring".into(),
        2 => "live".into(),
        3 => "no markers".into(),
        4 => "no outputs".into(),
        5 => "no flip times".into(),
        other => format!("code {other}"),
    }
}

fn latency_state_note(state: u32) -> String {
    match state {
        0 => "The latency monitor is off, so nothing is being timed.".into(),
        1 => "The monitor is measuring; numbers settle once markers arrive.".into(),
        2 => "Latency is being recorded.".into(),
        3 => "No frame markers have arrived yet, so there is nothing to time.".into(),
        4 => "No display outputs were found, so latency cannot be measured.".into(),
        5 => "Flip times are missing, so the monitor cannot work out latency.".into(),
        other => format!("Unknown latency state (code {other})."),
    }
}

fn latency_panel(status: &StatusSummary, two: bool) -> El {
    if !status.latency_available {
        return el();
    }
    let ns = status.latency_state;
    let (fg, bg) = if ns == 2 {
        (accent(), accent().alpha(0.1))
    } else if ns == 0 {
        (dim(), hover())
    } else {
        (warn(), warn().alpha(0.1))
    };
    let age = if status.latency_age_ms < 1000 {
        format!("{} ms", status.latency_age_ms)
    } else {
        format!("{:.1} s", status.latency_age_ms as f64 / 1000.0)
    };
    let stats = vec![
        stat("Mean", format!("{:.1} ms", status.latency_mean_us as f64 / 1000.0), None, false),
        stat("P99", format!("{:.1} ms", status.latency_p99_us as f64 / 1000.0), None, false),
        stat("Real", format!("{:.1} ms", status.latency_real_us as f64 / 1000.0), None, false),
        stat("Game", format!("{:.1} ms", status.latency_game_us as f64 / 1000.0), None, false),
        stat("Frame gen", format!("{:.1} ms", status.latency_fg_us as f64 / 1000.0), None, false),
        stat("Display", format!("{:.1} ms", status.latency_display_us as f64 / 1000.0), None, false),
    ];
    let mut content = col().w_full().gap(0.0).child(grid(two, 3, stats));
    if ns != 2 {
        content = content.child(el().h(10.0)).child(widgets::callout(
            if ns == 0 || ns == 1 { Tone::Info } else { Tone::Warn },
            text(latency_state_note(ns)).font(SMALL).color(muted()).wrap().w_full(),
        ));
    }
    content = content
        .child(el().h(12.0))
        .child(hairline(line()).w_full())
        .child(
            el().w_full().pt(8.0).child(
                row().w_full().gap(4.0).items_center()
                    .child(text("Snapshot age").font(MICRO).color(dim()))
                    .child(text(age).font(MICRO.mono()).color(dim()))
                    .child(text(". The probe reads once per launch.").font(MICRO).color(dim())),
            ),
        );
    widgets::section(
        "Latency",
        Some(badge(&latency_state_name(ns), fg, fg.alpha(0.3), bg)),
        content,
    )
}

pub fn view(state: &UiState, cx: &mut Cx<UiState>, rail_w: f32, _game: &GameEntry) -> El {
    let two = cx.window_size().0 - rail_w >= 672.0;
    let status = state.diag.status.as_ref();
    let mut content = col().w_full().gap(12.0);

    // Live status
    let aside = if let Some(status) = status {
        let (label, fg, border, fill) = heartbeat_label(status.age_seconds, status.protocol_version);
        Some(
            row().gap(6.0).items_center().child(badge(
                &format!("{}  {}s", label, status.age_seconds),
                fg,
                border,
                fill,
            )),
        )
    } else {
        Some(badge("not running", dim(), line(), hover()))
    };

    let mut body = col().w_full().gap(0.0);
    if let Some(status) = status {
        let shown_multiplier = if status.dynamic_mode && status.dynamic_running_multiplier > 0 {
            status.dynamic_running_multiplier
        } else {
            status.applied_multiplier
        };
        let mut stats = vec![
            stat(
                if status.dynamic_mode { "Running multiplier" } else { "Applied multiplier" },
                format!("{}x", shown_multiplier),
                Some(
                    if status.dynamic_mode && status.dynamic_running_multiplier > 0 {
                        "current dynamic count".into()
                    } else if status.applied_multiplier == status.desired_multiplier {
                        "matches the request".into()
                    } else {
                        format!("desired {}x", status.desired_multiplier)
                    },
                ),
                !status.dynamic_mode && status.applied_multiplier != status.desired_multiplier,
            ),
            stat("Dynamic", if status.dynamic_mode { "on".into() } else { "off".into() }, None, false),
            stat("Safe maximum", format!("{}x", status.safe_maximum_multiplier), None, false),
            stat(
                "Dynamic maximum",
                if status.dynamic_max_multiplier > 0 { format!("Up to {}x", status.dynamic_max_multiplier) } else { "Driver default".into() },
                Some(if status.dynamic_max_restart_required {
                    "restart required".into()
                } else if status.dynamic_max_ceiling > 0 {
                    format!("runtime ceiling {}x", status.dynamic_max_ceiling)
                } else {
                    String::new()
                }),
                status.dynamic_max_restart_required,
            ),
            stat("Real FPS", format!("{:.1}", status.real_fps), None, false),
            stat("Generated FPS", format!("{:.1}", status.dlss_fps), None, false),
            stat("Patch route", status.patch_route.clone(), None, false),
            stat("NVIDIA profile", status.nvidia_profile_name.clone(), None, false),
        ];
        if !two {
            stats.truncate(8);
        }
        body = body.child(grid(two, 4, stats));
    } else if state.diag.status_loading {
        let mut bars = col().w_full().gap(12.0);
        for _ in 0..2 {
            bars = bars.child(
                row().w_full().gap(16.0)
                    .child(el().grow(1.0).h(28.0).radius(3.0).fill(hover().alpha(0.6)))
                    .child(el().grow(1.0).h(28.0).radius(3.0).fill(hover().alpha(0.6)))
                    .child(el().grow(1.0).h(28.0).radius(3.0).fill(hover().alpha(0.6)))
                    .child(el().grow(1.0).h(28.0).radius(3.0).fill(hover().alpha(0.6))),
            );
        }
        body = body.child(bars);
    } else {
        body = body.child(
            text("No heartbeat in this folder. Launch the game with the mod installed and it shows up here within a couple of seconds.")
                .font(SMALL)
                .color(dim())
                .wrap()
                .w_full()
                .max_w(520.0),
        );
    }
    if let Some(error) = &state.diag.status_error {
        body = body.child(el().h(10.0)).child(widgets::callout(
            Tone::Danger,
            text(format!("Could not read the status file: {error}")).font(SMALL).color(muted()).wrap().w_full(),
        ));
    }
    let mut footer_line = row().w_full().gap(6.0).items_center()
        .child(text("Refreshes every 2 seconds while this tab is open.").font(MICRO).color(dim()));
    if let Some(status) = status {
        footer_line = footer_line.child(text(format!("pid {}", status.pid)).font(MICRO.mono()).color(dim()));
    }
    body = body
        .child(el().h(12.0))
        .child(hairline(line()).w_full())
        .child(el().w_full().pt(8.0).child(footer_line));
    content = content.child(widgets::section("Live status", aside, body));

    if let Some(status) = status {
        if status.latency_available {
            content = content.child(latency_panel(status, two));
        }
        let mut runtime = vec![
            runtime_item("Hook bridge", if status.bridge_ready { "loaded".into() } else { "not loaded".into() }, !status.bridge_ready),
            runtime_item("Game frame gen", if status.game_frame_generation_on { "on".into() } else { "off".into() }, false),
            runtime_item("Mod applied", if status.applied_frame_generation_on { "on".into() } else { "off".into() }, status.game_frame_generation_on && !status.applied_frame_generation_on),
            runtime_item("Graphics API", graphics_api_name(status.graphics_api), false),
            runtime_item("GPU family", gpu_family_name(status.gpu_family).to_string(), status.gpu_family == 3),
            runtime_item("NVIDIA tier", nvidia_tier_name(status.nvidia_tier), false),
            runtime_item("setOptions", if status.last_set_options_result == 0 { "accepted".into() } else { format!("code {}", status.last_set_options_result) }, status.last_set_options_result != 0),
            runtime_item("Protocol", status.protocol_version.to_string(), false),
        ];
        if !status.discovery_engine_name.is_empty() {
            runtime.push(runtime_item("Game engine", status.discovery_engine_name.clone(), false));
        }
        if !status.discovery_api.is_empty() {
            runtime.push(runtime_item("Game renderer", status.discovery_api.clone(), false));
        }
        if !status.discovery_feed.is_empty() {
            runtime.push(runtime_item("Scene feed", status.discovery_feed.clone(), false));
        }
        if status.xess_active {
            runtime.push(runtime_item("XeMFG", format!("{}x", status.xess_applied), false));
        }
        if status.dlss5_other_mod > 0 {
            let owner = match status.dlss5_other_mod {
                1 => "RenoDX DLSS".to_string(),
                2 => "RenoDX DLSS5".to_string(),
                3 => "OptiScaler NR".to_string(),
                4 => "Another NGX caller".to_string(),
                value => format!("Code {value}"),
            };
            runtime.push(runtime_item("DLSS 5 owner", owner, true));
        }
        let mut runtime_row = row().w_full().flex_wrap().gaps(10.0, 24.0).items_start();
        for item in runtime {
            runtime_row = runtime_row.child(item);
        }
        content = content.child(widgets::section(
            "Runtime",
            Some(text("from the last heartbeat").font(MICRO).color(dim())),
            runtime_row,
        ));
    }

    // Logs
    let mut logs = col().w_full().gap(10.0);
    let mut copy_button = widgets::button_with_icon(
        "logs-copy",
        "Copy",
        ButtonKind::Ghost,
        true,
        state.diag.log_text.is_empty(),
        Some(icons::glyph(icons::COPY, 11.0, muted())),
    );
    copy_button = copy_button.on_press(|s: &mut UiState, tx: &mut Tx| diagnostics_state::copy_log(s, tx));
    let actions = row().gap(2.0).items_center()
        .child(copy_button)
        .child(
            widgets::button_with_icon("logs-open-folder", "Open folder", ButtonKind::Ghost, true, false, Some(icons::glyph(icons::FOLDEROPEN, 11.0, muted())))
                .on_press(|s: &mut UiState, _tx: &mut Tx| s.start_open_work_folder()),
        );
    if state.diag.files_loading {
        logs = logs.child(
            col().w_full().gap(8.0)
                .child(el().w_full().h(40.0).radius(4.0).fill(hover().alpha(0.6)))
                .child(el().w_full().h(40.0).radius(4.0).fill(hover().alpha(0.6))),
        );
    } else if let Some(error) = &state.diag.files_error {
        logs = logs.child(widgets::callout(
            Tone::Danger,
            text(format!("Could not list the logs: {error}")).font(SMALL).color(muted()).wrap().w_full(),
        ));
    } else if state.diag.files.is_empty() {
        logs = logs.child(
            text("No log files in the mod folder yet. They appear after the game has run with the mod loaded.")
                .font(SMALL)
                .color(dim())
                .wrap()
                .w_full(),
        );
    } else {
        let mut file_list = if two {
            col().w(252.0)
        } else {
            col().w_full()
        };
        file_list = file_list.shrink().radius(5.0).border(1.0, line());
        for (index, file) in state.diag.files.iter().enumerate() {
            let selected = state.diag.selected_log.as_deref() == Some(file.path.as_str());
            let path = file.path.clone();
            let mut item = col().w_full().gap(2.0).px(10.0).py(6.0)
                .fill(if selected { hover() } else { rune::Color::TRANSPARENT })
                .hover_fill(hover().alpha(0.5))
                .on_press(move |s: &mut UiState, _tx: &mut Tx| diagnostics_state::open_log(s, path.clone()))
                .child(
                    text(file.name.clone()).font(MONO)
                        .color(if selected { ink() } else { muted() })
                        .truncate()
                        .help(file.name.clone()),
                )
                .child(
                    row().w_full().justify_between().gap(8.0).items_center()
                        .child(text(format_bytes(file.size_bytes)).font(rune::tok::TextStyle::new(10.0, 400.0).mono()).color(dim()))
                        .child(text(relative_time(file.modified)).font(rune::tok::TextStyle::new(10.0, 400.0)).color(dim())),
                );
            item = item.key(format!("log-file-{index}")).role("button").label(file.name.clone()).focusable(true);
            file_list = file_list.child(item);
            if index + 1 < state.diag.files.len() {
                file_list = file_list.child(el().w_full().h(1.0).fill(line()));
            }
        }
        let mut text_col = col().grow(1.0).shrink().min_w(0.0).gap(4.0);
        if state.diag.log_loading {
            text_col = text_col.child(el().w_full().h(180.0).radius(5.0).fill(hover().alpha(0.6)));
        } else if let Some(error) = &state.diag.log_error {
            text_col = text_col.child(widgets::callout(
                Tone::Danger,
                text(format!("Could not read that log: {error}")).font(SMALL).color(muted()).wrap().w_full(),
            ));
        } else {
            let log_view = col()
                .w_full()
                .min_h(150.0)
                .max_h(320.0)
                .scroll(ScrollSpec { stick_bottom: false })
                .fill(bg())
                .border(1.0, line())
                .radius(5.0)
                .padding(10.0)
                .child(
                    text(state.diag.log_text.clone())
                        .font(MONO.lh(17.05))
                        .color(muted())
                        .wrap()
                        .selectable(true)
                        .w_full(),
                );
            text_col = text_col.child(log_view);
            if let Some(path) = &state.diag.selected_log {
                text_col = text_col.child(
                    text(middle_truncate(path, 90))
                        .font(rune::tok::TextStyle::new(10.0, 400.0).mono())
                        .color(dim())
                        .truncate()
                        .help(path.clone()),
                );
            }
        }
        let log_body = if two {
            row().w_full().gap(12.0).items_start().child(file_list).child(text_col)
        } else {
            col().w_full().gap(10.0).child(file_list.w_full()).child(text_col)
        };
        logs = logs.child(log_body);
    }
    content = content.child(widgets::section("Logs", Some(actions), logs));

    col()
        .key("diagnostics-scroll")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec { stick_bottom: false })
        .child(el().w_full().padding(16.0).child(content))
}
