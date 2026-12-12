use rune::{Align, Cx, El, ScrollSpec, Tx, col, el, hairline, row, text, text_input};

use crate::model::{GameEntry, GameSettings};

use super::icons;
use super::settings_state::CaptureTarget;
use super::settings_view;
use super::state::UiState;
use super::theme::*;
use super::widgets::{self, ButtonKind, Tone};
use super::wizard_state::{self, WizardStep, WizardUi};

const MODE_CARDS: &[(&str, &str, &str)] = &[
    ("follow", "Follow game", "The game keeps its own choice, exactly as without the mod."),
    ("fixed", "Fixed", "One multiplier at all times, whatever the game asks for."),
    ("dynamic", "Dynamic", "Shifts between multipliers to hold a target frame rate."),
];
const MULTIPLIER_CARDS: &[(&str, &str, &str)] = &[
    ("2", "2x", "the game's own rate"),
    ("3", "3x", "light boost"),
    ("4", "4x", "steady extra frames"),
    ("5", "5x", "heavy"),
    ("6", "6x", "most the card can do"),
];
const PRESET_CARDS: &[(&str, &str, &str)] = &[
    ("0", "Game / driver", "Whatever the game and the NVIDIA app already use."),
    ("1", "A", "The standard model, same as most games default to."),
    ("2", "B", "Improves how interface elements look, and it helps when frame generation freezes the picture."),
    ("3", "C", "The lighter performance model. Needs DLSS-G 310.9.16 or newer."),
];
const VSYNC_CARDS: &[(&str, &str, &str)] = &[
    ("0", "Game / driver", "The game and the NVIDIA control panel decide."),
    ("1", "Off", "Presents frames without V-Sync. First thing to try when the picture blinks."),
    ("2", "On", "Forces V-Sync on, overriding the game."),
];
const SR_ROWS: &[(&str, &str, &str)] = &[
    ("0", "Game / driver", "Whatever the game or the NVIDIA app already picked."),
    ("10", "J", "Transformer model with a little less ghosting and a little more flicker than K."),
    ("11", "K", "Transformer model with the best image quality. The usual pick."),
    ("12", "L", "Newer transformer preset, meant for the Ultra Performance mode."),
    ("13", "M", "Newer transformer preset, meant for the Performance mode."),
];
const RR_ROWS: &[(&str, &str, &str)] = &[
    ("0", "Game / driver", "Whatever the game or the NVIDIA app already picked."),
    ("4", "D", "The first transformer model. Most games use this today."),
    ("5", "E", "The newer transformer model. Games with a depth of field guide need it."),
    ("6", "F", "Second generation model, RR2. Needs NVIDIA driver 580 or newer."),
];
const LANGUAGES: &[(&str, &str)] = &[
    ("auto", "Auto (system)"), ("en", "English"), ("fr-FR", "French"), ("ru-RU", "Russian"),
    ("zh-CN", "Chinese (simplified)"), ("uk-UA", "Ukrainian"), ("it-IT", "Italian"),
    ("sv-SE", "Swedish"), ("tr-TR", "Turkish"), ("vi-VN", "Vietnamese"),
];
const FLIP: &[(&str, &str)] = &[("auto", "Inherit"), ("on", "On"), ("off", "Off")];

fn switch<F>(key: String, label: String, checked: bool, disabled: bool, action: F) -> El
where
    F: Fn(&mut UiState) + Clone + 'static,
{
    let mut sw = el()
        .key(key)
        .role("switch")
        .label(label)
        .checked(checked)
        .focusable(!disabled)
        .w(32.0)
        .h(18.0)
        .radius(9.0)
        .fill(if checked { accent().alpha(0.25) } else { hover() })
        .border(1.0, if checked { accent().alpha(0.5) } else { line() });
    if disabled {
        sw = sw.disabled(true).opacity(0.45);
    } else {
        sw = sw.on_press(move |s: &mut UiState, _tx: &mut Tx| action(s));
    }
    sw.child(
        el()
            .absolute(if checked { 16.0 } else { 2.0 }, 3.0)
            .size(12.0, 12.0)
            .radius(6.0)
            .fill(if checked { accent() } else { dim() }),
    )
}

fn setting_row(label: &str, hint: Option<&str>, control: El) -> El {
    let mut copy = col().grow(1.0).shrink().min_w(0.0).gap(2.0)
        .child(text(label).font(BODY_12.lh(17.4)).color(ink()));
    if let Some(hint) = hint {
        copy = copy.child(text(hint).font(MICRO.lh(14.44)).color(muted()).wrap().w_full());
    }
    row().w_full().gap(16.0).items_center().px(14.0).py(10.0)
        .child(copy)
        .child(el().w(220.0).shrink().child(control))
}

fn rec_badge() -> El {
    text("REC")
        .font(rune::tok::TextStyle::new(8.0, 400.0).mono().tracking(0.4).lh(11.6))
        .color(dim())
        .px(4.0)
        .radius(3.0)
        .border(1.0, line())
}

fn choice_card<F>(
    key: String,
    title: &str,
    desc: &str,
    selected: bool,
    recommended: bool,
    compact: bool,
    action: F,
) -> El
where
    F: Fn(&mut UiState) + Clone + 'static,
{
    let mut title_line = row().gap(6.0).items_center();
    if compact {
        title_line = title_line.justify_center();
    }
    title_line = title_line.child(text(title).font(BUTTON_SMALL.lh(17.4)).color(ink()));
    if selected {
        title_line = title_line.child(icons::glyph(icons::CHECK, 11.0, accent()));
    } else if recommended {
        title_line = title_line.child(rec_badge());
    }
    let mut card = col()
        .key(key)
        .role("radio")
        .label(title)
        .checked(selected)
        .focusable(true)
        .press_on_return()
        .grow(1.0)
        .shrink()
        .flex_basis(0.0)
        .min_w(0.0)
        .gap(4.0)
        .px(12.0)
        .py(if compact { 8.0 } else { 10.0 })
        .radius(5.0)
        .fill(if selected { accent().alpha(0.07) } else { raised() })
        .border(1.0, if selected { accent().alpha(0.6) } else { line() })
        .hover_fill(hover().alpha(0.4))
        .on_press(move |s: &mut UiState, _tx: &mut Tx| action(s))
        .child(title_line)
        .child(
            text(desc)
                .font(if compact {
                    rune::tok::TextStyle::new(9.5, 400.0).lh(13.06)
                } else {
                    MICRO.lh(14.44)
                })
                .color(muted())
                .align(if compact { Align::Center } else { Align::Start })
                .wrap()
                .w_full(),
        );
    if compact {
        card = card.items_center();
    }
    card
}

fn preset_row<F>(key: String, label: &str, desc: &str, selected: bool, recommended: bool, action: F) -> El
where
    F: Fn(&mut UiState) + Clone + 'static,
{
    let mut row_el = row()
        .key(key)
        .role("radio")
        .label(label)
        .checked(selected)
        .focusable(true)
        .press_on_return()
        .w_full()
        .gap(12.0)
        .items_baseline()
        .px(12.0)
        .py(8.0)
        .fill(if selected { accent().alpha(0.07) } else { rune::Color::TRANSPARENT })
        .hover_fill(hover().alpha(0.4))
        .on_press(move |s: &mut UiState, _tx: &mut Tx| action(s))
        .child(
            text(label)
                .font(rune::tok::TextStyle::new(10.0, 400.0).mono().tracking(0.3).lh(14.5))
                .color(if selected { accent() } else { dim() })
                .w(84.0)
                .shrink(),
        )
        .child(text(desc).font(SMALL.lh(15.81)).color(muted()).wrap().grow(1.0).shrink().min_w(0.0));
    if recommended {
        row_el = row_el.child(rec_badge());
    }
    if selected {
        row_el = row_el.child(icons::glyph(icons::CHECK, 11.0, accent()));
    }
    row_el
}

fn cards_row(cards: Vec<El>) -> El {
    let mut line = row().w_full().gap(8.0).items_stretch();
    for card in cards {
        line = line.child(card);
    }
    line
}

fn two_cards(first: El, second: El) -> El {
    row().w_full().gap(8.0).items_stretch().child(first).child(second)
}

fn label_of(options: &[(&str, &str)], value: &str) -> String {
    options
        .iter()
        .find(|(key, _)| *key == value)
        .map(|(_, label)| (*label).to_string())
        .unwrap_or_else(|| value.to_string())
}

fn summary_groups(draft: &GameSettings) -> Vec<(&'static str, Vec<(&'static str, String)>)> {
    let mut frame_gen = vec![("Mode", label_of(&[
        ("follow", "Follow game"), ("fixed", "Fixed"), ("dynamic", "Dynamic"),
    ], &draft.mode))];
    if draft.mode == "fixed" {
        frame_gen.push(("Multiplier", format!("{}x", draft.multiplier)));
    }
    if draft.mode == "dynamic" {
        frame_gen.push((
            "Target",
            if draft.dynamic_lock_to_refresh_rate {
                "display refresh rate".to_string()
            } else {
                format!("{} FPS", draft.dynamic_custom_target_frame_rate)
            },
        ));
    }
    vec![
        ("Frame generation", frame_gen),
        ("Presentation", vec![
            ("Preset", label_of(&[("0", "Game / driver"), ("1", "A"), ("2", "B"), ("3", "C")], &draft.dlssg_preset.to_string())),
            ("V-Sync", label_of(&[("0", "Game / driver"), ("1", "Off"), ("2", "On")], &draft.vsync_mode.to_string())),
            ("Reflex limit", if draft.reflex_frame_limit_fps == 0 { "left to the game".to_string() } else { format!("{} FPS", draft.reflex_frame_limit_fps) }),
        ]),
        ("Image models", vec![
            ("Super Resolution", label_of(&[("0", "Game / driver"), ("10", "J"), ("11", "K"), ("12", "L"), ("13", "M")], &draft.dlss_sr_preset.to_string())),
            ("Ray Reconstruction", label_of(&[("0", "Game / driver"), ("4", "D"), ("5", "E"), ("6", "F")], &draft.dlss_rr_preset.to_string())),
        ]),
        ("In-game menu", vec![
            ("Language", label_of(LANGUAGES, &draft.language)),
            ("Menu key", if draft.toggle_key.is_empty() { "default (Backspace)".to_string() } else { "custom key".to_string() }),
            ("Pinned FPS", if draft.pinned_fps { "on".to_string() } else { "off".to_string() }),
            ("Layout scale", if draft.layout_scale.is_empty() { "default".to_string() } else { draft.layout_scale.clone() }),
        ]),
        ("Compatibility", vec![
            ("RTX 30 flip metering", match draft.rtx30_flip_metering { None => "Inherit".to_string(), Some(true) => "On".to_string(), Some(false) => "Off".to_string() }),
            ("GPU name override", if draft.gpu_name_override { "on".to_string() } else { "off".to_string() }),
        ]),
        ("Diagnostics", vec![
            ("Interval logging", if draft.interval_logging { "on".to_string() } else { "off".to_string() }),
            ("Generated-only debug", if draft.generated_only_debug { "on".to_string() } else { "off".to_string() }),
        ]),
    ]
}

fn wizard_number(
    state: &UiState,
    key: &'static str,
    label: &str,
    pick: fn(&WizardUi) -> &rune::TextEdit,
    pick_mut: fn(&mut WizardUi) -> &mut rune::TextEdit,
    disabled: bool,
) -> El {
    let wizard = state.wizard.as_ref().unwrap();
    let mut input = text_input(pick(wizard), BODY.mono())
        .key(key)
        .label(label)
        .align_y(Align::Center)
        .w_full()
        .h(32.0)
        .px(8.0)
        .radius(5.0)
        .fill(elevated())
        .border(1.0, line())
        .color(ink())
        .on_edit(move |s: &mut UiState| {
            let w = s.wizard.as_mut().unwrap();
            pick_mut(w)
        });
    if disabled {
        input = input.disabled(true).opacity(0.45);
    }
    input
}

fn step_content(state: &UiState, draft: &GameSettings, game: &GameEntry, step: WizardStep, two: bool) -> El {
    let _ = two;
    match step {
        WizardStep::Mode => cards_row(
            MODE_CARDS
                .iter()
                .map(|(value, label, desc)| {
                    let value = value.to_string();
                    choice_card(
                        format!("wizard-mode-{value}"),
                        label,
                        desc,
                        draft.mode == value,
                        value == "follow",
                        false,
                        move |s: &mut UiState| {
                            if let Some(d) = s.wizard.as_mut().and_then(|w| w.draft.as_mut()) {
                                d.mode = value.clone();
                            }
                        },
                    )
                })
                .collect(),
        ),
        WizardStep::Multiplier => {
            let cards = MULTIPLIER_CARDS
                .iter()
                .map(|(value, label, desc)| {
                    let value = value.to_string();
                    choice_card(
                        format!("wizard-multiplier-{value}"),
                        label,
                        desc,
                        draft.multiplier.to_string() == value,
                        value == "2",
                        true,
                        move |s: &mut UiState| {
                            if let Some(d) = s.wizard.as_mut().and_then(|w| w.draft.as_mut()) {
                                d.multiplier = value.parse().unwrap_or(2);
                            }
                        },
                    )
                })
                .collect();
            let note = match game.compat.nvidia_tier {
                6 => "NVIDIA publishes a 6x ceiling for this title.",
                4 => "NVIDIA publishes a 4x ceiling for this title.",
                _ => "NVIDIA publishes no ceiling for this title, so the mod and the card decide.",
            };
            col().w_full().gap(10.0).child(cards_row(cards)).child(text(note).font(MICRO.lh(15.23)).color(muted()).wrap().w_full())
        }
        WizardStep::Target => {
            let lock_switch = switch(
                "wizard-lock-switch".to_string(),
                "Lock to the display refresh rate".to_string(),
                draft.dynamic_lock_to_refresh_rate,
                false,
                |s| {
                    if let Some(d) = s.wizard.as_mut().and_then(|w| w.draft.as_mut()) {
                        d.dynamic_lock_to_refresh_rate = !d.dynamic_lock_to_refresh_rate;
                    }
                },
            );
            let lock_row = setting_row(
                "Lock to the display refresh rate",
                Some("Aim at whatever the display runs at."),
                row().w_full().justify_end().child(lock_switch),
            );
            let fps = wizard_number(
                state,
                "wizard-custom-fps",
                "Custom target FPS",
                |w| &w.custom_fps,
                |w| &mut w.custom_fps,
                draft.dynamic_lock_to_refresh_rate,
            );
            let fps_row = setting_row(
                "Custom target FPS",
                Some("Used when the lock is off. 30 to 1000."),
                fps,
            );
            col().w_full().radius(5.0).border(1.0, line()).fill(raised())
                .child(lock_row).child(hairline(line().alpha(0.6)).w_full()).child(fps_row)
        }
        WizardStep::Preset => {
            let cards: Vec<El> = PRESET_CARDS
                .iter()
                .map(|(value, label, desc)| {
                    let value = value.to_string();
                    choice_card(
                        format!("wizard-preset-{value}"),
                        label,
                        desc,
                        draft.dlssg_preset.to_string() == value,
                        value == "0",
                        false,
                        move |s: &mut UiState| {
                            if let Some(d) = s.wizard.as_mut().and_then(|w| w.draft.as_mut()) {
                                d.dlssg_preset = value.parse().unwrap_or(0);
                            }
                        },
                    )
                })
                .collect();
            let mut pairs = col().w_full().gap(8.0);
            let mut iter = cards.into_iter();
            while let (Some(a), Some(b)) = (iter.next(), iter.next()) {
                pairs = pairs.child(two_cards(a, b));
            }
            pairs
        }
        WizardStep::Pacing => {
            let cards: Vec<El> = VSYNC_CARDS
                .iter()
                .map(|(value, label, desc)| {
                    let value = value.to_string();
                    choice_card(
                        format!("wizard-vsync-{value}"),
                        label,
                        desc,
                        draft.vsync_mode.to_string() == value,
                        value == "0",
                        false,
                        move |s: &mut UiState| {
                            if let Some(d) = s.wizard.as_mut().and_then(|w| w.draft.as_mut()) {
                                d.vsync_mode = value.parse().unwrap_or(0);
                            }
                        },
                    )
                })
                .collect();
            let reflex = wizard_number(
                state,
                "wizard-reflex-fps",
                "Reflex FPS limit",
                |w| &w.reflex_fps,
                |w| &mut w.reflex_fps,
                draft.mode == "dynamic",
            );
            let reflex_row = setting_row(
                "Reflex FPS limit",
                Some(if draft.mode == "dynamic" { "Not used in dynamic mode." } else { "0 leaves the game's own limiter alone." }),
                reflex,
            );
            col().w_full().gap(12.0).child(cards_row(cards))
                .child(el().w_full().radius(5.0).border(1.0, line()).fill(raised()).child(reflex_row))
        }
        WizardStep::Image => {
            let mut sr = col().w_full().radius(5.0).border(1.0, line()).fill(raised());
            for (index, (value, label, desc)) in SR_ROWS.iter().enumerate() {
                let value = value.to_string();
                let selected = draft.dlss_sr_preset.to_string() == value;
                if index > 0 {
                    sr = sr.child(hairline(line().alpha(0.4)).w_full());
                }
                sr = sr.child(preset_row(
                    format!("wizard-sr-{value}"),
                    label,
                    desc,
                    selected,
                    value == "0",
                    move |s: &mut UiState| {
                        if let Some(d) = s.wizard.as_mut().and_then(|w| w.draft.as_mut()) {
                            d.dlss_sr_preset = value.parse().unwrap_or(0);
                        }
                    },
                ));
            }
            let mut rr = col().w_full().radius(5.0).border(1.0, line()).fill(raised());
            for (index, (value, label, desc)) in RR_ROWS.iter().enumerate() {
                let value = value.to_string();
                let selected = draft.dlss_rr_preset.to_string() == value;
                if index > 0 {
                    rr = rr.child(hairline(line().alpha(0.4)).w_full());
                }
                rr = rr.child(preset_row(
                    format!("wizard-rr-{value}"),
                    label,
                    desc,
                    selected,
                    value == "0",
                    move |s: &mut UiState| {
                        if let Some(d) = s.wizard.as_mut().and_then(|w| w.draft.as_mut()) {
                            d.dlss_rr_preset = value.parse().unwrap_or(0);
                        }
                    },
                ));
            }
            col().w_full().gap(16.0)
                .child(col().w_full().gap(6.0).child(text("SUPER RESOLUTION").font(LABEL.tracking(0.44)).color(dim())).child(sr))
                .child(col().w_full().gap(6.0).child(text("RAY RECONSTRUCTION").font(LABEL.tracking(0.44)).color(dim())).child(rr))
                .child(text("Both apply live, in DirectX 12 games only. A preset picked here also overrides the NVIDIA app for that session.").font(MICRO.lh(15.23)).color(muted()).wrap().w_full())
        }
        WizardStep::Menu => {
            let language = settings_view::select_field(
                state,
                "wizard-language",
                "Menu language",
                &draft.language,
                label_of(LANGUAGES, &draft.language),
                LANGUAGES,
                false,
                |s, value| {
                    if let Some(d) = s.wizard.as_mut().and_then(|w| w.draft.as_mut()) {
                        d.language = value.to_string();
                    }
                },
            );
            let capture = settings_view::capture_control(
                "wizard-toggle-key".to_string(),
                draft.toggle_key.clone(),
                "Menu key".to_string(),
                state.settings.capture == Some(CaptureTarget::WizardToggleKey),
                CaptureTarget::WizardToggleKey,
                false,
                |s| {
                    if let Some(d) = s.wizard.as_mut().and_then(|w| w.draft.as_mut()) {
                        d.toggle_key.clear();
                    }
                },
            );
            let pinned = switch(
                "wizard-pinned-switch".to_string(),
                "Pinned FPS".to_string(),
                draft.pinned_fps,
                false,
                |s| {
                    if let Some(d) = s.wizard.as_mut().and_then(|w| w.draft.as_mut()) {
                        d.pinned_fps = !d.pinned_fps;
                    }
                },
            );
            let layout = text_input(
                &state.wizard.as_ref().unwrap().layout_scale,
                BODY,
            )
            .key("wizard-layout-scale")
            .label("Menu layout scale")
            .align_y(Align::Center)
            .placeholder("default", dim())
            .w_full()
            .h(32.0)
            .px(8.0)
            .radius(5.0)
            .fill(elevated())
            .border(1.0, line())
            .color(ink())
            .on_edit(|s: &mut UiState| {
                let w = s.wizard.as_mut().unwrap();
                &mut w.layout_scale
            });
            let mut boxed = col().w_full().radius(5.0).border(1.0, line()).fill(raised());
            boxed = boxed
                .child(setting_row("Menu language", Some("Only changes the mod's own menu."), language))
                .child(hairline(line().alpha(0.6)).w_full())
                .child(setting_row("Menu key", Some("Empty keeps the mod's default, Backspace."), capture))
                .child(hairline(line().alpha(0.6)).w_full())
                .child(setting_row("Pinned FPS", Some("A small real and generated FPS readout in game."), row().w_full().justify_end().child(pinned)))
                .child(hairline(line().alpha(0.6)).w_full())
                .child(setting_row("Menu layout scale", Some("Empty means the default size."), layout));
            boxed
        }
        WizardStep::Compat => {
            let current = match draft.rtx30_flip_metering { None => "auto", Some(true) => "on", Some(false) => "off" };
            let flip = settings_view::segmented(
                state,
                "wizard-flip",
                "RTX 30 flip metering",
                current,
                FLIP,
                false,
                true,
                |s, value| {
                    if let Some(d) = s.wizard.as_mut().and_then(|w| w.draft.as_mut()) {
                        d.rtx30_flip_metering = match value { "on" => Some(true), "off" => Some(false), _ => None };
                    }
                },
            );
            let gpu_switch = switch(
                "wizard-gpu-switch".to_string(),
                "GPU name override".to_string(),
                draft.gpu_name_override,
                false,
                |s| {
                    if let Some(d) = s.wizard.as_mut().and_then(|w| w.draft.as_mut()) {
                        d.gpu_name_override = !d.gpu_name_override;
                    }
                },
            );
            let mut boxed = col().w_full().radius(5.0).border(1.0, line()).fill(raised());
            boxed = boxed
                .child(setting_row("RTX 30 flip metering", Some("Inherit keeps the mod's own default, the newer pacing."), flip))
                .child(hairline(line().alpha(0.6)).w_full())
                .child(setting_row("GPU name override", Some("Tells the game the card is an RTX 4090 so its Frame Generation option appears. RTX 30 only."), row().w_full().justify_end().child(gpu_switch)));
            boxed
        }
        WizardStep::Debug => {
            let interval = switch(
                "wizard-interval-switch".to_string(),
                "Interval logging".to_string(),
                draft.interval_logging,
                false,
                |s| {
                    if let Some(d) = s.wizard.as_mut().and_then(|w| w.draft.as_mut()) {
                        d.interval_logging = !d.interval_logging;
                    }
                },
            );
            let debug = switch(
                "wizard-debug-switch".to_string(),
                "Generated-only debug".to_string(),
                draft.generated_only_debug,
                false,
                |s| {
                    if let Some(d) = s.wizard.as_mut().and_then(|w| w.draft.as_mut()) {
                        d.generated_only_debug = !d.generated_only_debug;
                    }
                },
            );
            let mut boxed = col().w_full().radius(5.0).border(1.0, line()).fill(raised());
            boxed = boxed
                .child(setting_row("Interval logging", Some("Per-frame timing lines in the mod's log. RTX 40 and 50 keep it on regardless."), row().w_full().justify_end().child(interval)))
                .child(hairline(line().alpha(0.6)).w_full())
                .child(setting_row("Generated-only debug", Some("A mod debugging switch for bug reports."), row().w_full().justify_end().child(debug)));
            boxed
        }
        WizardStep::Summary => {
            let mut body = col().w_full().gap(12.0);
            for (title, rows) in summary_groups(draft) {
                let mut group = col().w_full().gap(0.0)
                    .child(text(title.to_uppercase()).font(LABEL.tracking(0.44).lh(15.95)).color(dim()))
                    .child(el().h(4.0));
                for (index, (label, value)) in rows.into_iter().enumerate() {
                    if index > 0 {
                        group = group.child(hairline(line().alpha(0.4)).w_full());
                    }
                    group = group.child(
                        row().w_full().justify_between().gap(16.0).py(6.0)
                            .child(text(label).font(SMALL.lh(16.68)).color(muted()))
                            .child(text(value).font(SMALL.lh(16.68)).color(ink())),
                    );
                }
                body = body.child(group);
            }
            body.child(text("Written to RTXMFG-Universal.json and RTX40MFG-UI.ini in the mod's MFG-Unlocker folder beside the game executable. You can change any of it later in the Settings tab or the mod's menu.").font(MICRO.lh(15.23)).color(muted()).wrap().w_full())
        }
    }
}

pub fn dialog(state: &UiState, cx: &mut Cx<UiState>, game: &GameEntry) -> El {
    let Some(wizard) = &state.wizard else {
        return el().key("wizard-missing");
    };
    let saving = wizard.saving;
    let (width, height) = cx.window_size();
    let panel_w = (width - 48.0).clamp(320.0, 920.0);
    let narrow = panel_w < 700.0;
    let max_panel_h = (height - 48.0).max(260.0);
    let current_step = wizard.draft.as_ref().and_then(|_| {
        let (steps, index) = wizard_state::current_index(wizard);
        steps.get(index).copied()
    });
    let is_summary = current_step == Some(WizardStep::Summary);
    let image_h = (current_step == Some(WizardStep::Image)).then_some(603.0_f32);
    let fit_height = narrow || max_panel_h < 430.0 || is_summary || image_h.is_some();
    let fixed_h = fit_height.then(|| {
        if narrow {
            (height - 16.0).max(240.0)
        } else if let Some(image_h) = image_h {
            image_h.min(max_panel_h)
        } else {
            max_panel_h
        }
    });
    let body: El;
    let mut footer_controls = row().gap(8.0).items_center();
    let mut footer_left = row().gap(8.0).items_center();

    if let Some(draft) = &wizard.draft {
        let (steps, index) = wizard_state::current_index(wizard);
        let step = steps.get(index).copied().unwrap_or(WizardStep::Mode);
        let last = index + 1 == steps.len();

        let mut nav = col().w(190.0).shrink().h_full().px(10.0).py(12.0).gap(2.0).fill(bg());
        for (position, candidate) in steps.iter().enumerate() {
            let active = *candidate == step;
            let done = position < index;
            let chosen = *candidate;
            let mut item = row()
                .key(format!("wizard-step-{position}"))
                .role("button")
                .label(candidate.short())
                .focusable(!saving)
                .w_full()
                .gap(8.0)
                .items_center()
                .px(10.0)
                .py(6.0)
                .radius(4.0)
                .fill(if active { elevated() } else { rune::Color::TRANSPARENT })
                .hover_fill(hover().alpha(0.5))
                .on_press(move |s: &mut UiState, _tx: &mut Tx| wizard_state::go(s, chosen))
                .child(icons::glyph(candidate.icon(), 13.0, if active { accent() } else { muted() }))
                .child(text(candidate.short()).font(SMALL).color(if active { ink() } else { muted() }).truncate().grow(1.0));
            if done {
                item = item.child(icons::glyph(icons::CHECK, 10.0, dim()));
            }
            nav = nav.child(item);
        }

        let content = step_content(state, draft, game, step, panel_w > 760.0);
        let mut step_panel = col()
            .key("wizard-step-content")
            .grow(1.0)
            .shrink()
            .min_w(0.0)
            ;
        if fit_height {
            step_panel = step_panel
                .min_h(0.0)
                .scroll(ScrollSpec { stick_bottom: false });
        }
        let step_panel = step_panel.child(
                col().w_full().px(24.0).py(20.0).gap(0.0)
                    .child(
                        row().w_full().justify_between().gap(12.0).items_center()
                            .child(
                                text(step.short().to_uppercase())
                                    .font(rune::tok::TextStyle::new(9.5, 400.0).mono().tracking(0.76).lh(13.78))
                                    .color(muted()),
                            )
                            .child(
                                text(format!("{} / {}", index + 1, steps.len()))
                                    .font(rune::tok::TextStyle::new(9.5, 400.0).mono().tracking(0.76).lh(13.78))
                                    .color(muted()),
                            ),
                    )
                    .child(el().h(8.0))
                    .child(text(step.question()).font(TITLE.tracking(-0.17).lh(23.38)).color(ink()).wrap().w_full())
                    .child(el().h(6.0))
                    .child(text(step.intro()).font(BODY_12.lh(19.5)).color(muted()).wrap().max_w(468.0))
                    .child(el().h(16.0))
                    .child(content),
            );
        let body_row = row()
            .w_full()
            .grow(1.0)
            .min_h(if fit_height { 0.0 } else { 340.0 });
        body = if narrow {
            body_row.child(step_panel)
        } else {
            body_row.child(nav).child(el().w(1.0).h_full().fill(line())).child(step_panel)
        };

        footer_left = footer_left.child(
            widgets::button("wizard-reset", "Reset to recommended", ButtonKind::Ghost, true, saving)
                .on_press(|s: &mut UiState, tx: &mut Tx| wizard_state::reset_to_recommended(s, tx)),
        );
        footer_controls = footer_controls
            .child(
                widgets::button("wizard-back", "Back", ButtonKind::Ghost, true, saving || index == 0)
                    .on_press(|s: &mut UiState, _tx: &mut Tx| wizard_state::back(s)),
            );
        if last {
            footer_controls = footer_controls.child(
                widgets::button_with_icon("wizard-save", "Save settings", ButtonKind::Secondary, true, saving, Some(icons::glyph(icons::SAVE, 12.0, ink())))
                    .on_press(|s: &mut UiState, _tx: &mut Tx| wizard_state::save(s)),
            );
        } else {
            footer_controls = footer_controls.child(
                widgets::button("wizard-next", "Next", ButtonKind::Secondary, true, saving)
                    .on_press(|s: &mut UiState, _tx: &mut Tx| wizard_state::next(s)),
            );
        }
    } else if let Some(error) = &wizard.error {
        body = col().w_full().grow(1.0).padding(20.0).child(widgets::callout(
            Tone::Danger,
            text(error.clone()).font(BODY).color(muted()).wrap().w_full(),
        ));
    } else {
        body = col().w_full().grow(1.0).padding(20.0)
            .child(el().w_full().h(64.0).radius(5.0).fill(hover().alpha(0.6)))
            .child(el().w_full().h(180.0).radius(5.0).fill(hover().alpha(0.6)));
    }

    let mut panel = col()
        .key("wizard-dialog")
        .w(panel_w)
        .max_h(max_panel_h)
        .radius(6.0)
        .fill(elevated())
        .border(1.0, line_strong())
        .modal_tx(true, |s: &mut UiState, _: &mut Tx| wizard_state::close(s))
        .on_escape(|s: &mut UiState, _: &mut Tx| wizard_state::close(s))
        .focus_return("settings-guided-setup")
        ;
    if let Some(fixed_h) = fixed_h {
        panel = panel.h(fixed_h);
    }
    panel = panel
        .child(
            row().w_full().h(40.0).px(14.0).items_center().justify_between()
                .child(text(format!("Guided setup: {}", wizard.game_name)).font(rune::tok::TextStyle::new(13.0, 600.0).tracking(-0.13)).color(ink()))
                .child(
                    el().key("wizard-close-x").role("button").label("Close").focusable(!saving)
                        .size(24.0, 24.0).center().radius(4.0).hover_fill(hover()).disabled(saving)
                        .on_press(|s: &mut UiState, _tx: &mut Tx| wizard_state::close(s))
                        .child(icons::glyph(icons::X, 13.0, dim())),
                ),
        )
        .child(hairline(line()).w_full())
        .child(body)
        .child(hairline(line()).w_full())
        .child(
            row().w_full().justify_end().gap(8.0).px(14.0).py(10.0)
                .child(footer_left)
                .child(footer_controls),
        );

    el().key("wizard-backdrop")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .center()
        .fill(bg().alpha(0.85))
        .child(panel)
}
