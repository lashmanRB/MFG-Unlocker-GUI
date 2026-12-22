use rune::{Align, Cx, El, PopupMenu, ScrollSpec, Tx, col, el, hairline, row, text, text_input};

use crate::model::{GameEntry, GameSettings};

use super::icons;
use super::keys;
use super::settings_state::{self, CaptureTarget, NumField};
use super::state::UiState;
use super::theme::*;
use super::widgets::{self, ButtonKind, Tone};
use super::wizard_state;

const MODE: &[(&str, &str)] = &[("follow", "Follow game"), ("fixed", "Fixed"), ("dynamic", "Dynamic")];
const DLSS_G: &[(&str, &str)] = &[("0", "Game / driver"), ("1", "A"), ("2", "B"), ("3", "C")];
const DLSS_SR: &[(&str, &str)] = &[
    ("0", "Game / driver"), ("10", "J"), ("11", "K"), ("12", "L"), ("13", "M"),
];
const DLSS_RR: &[(&str, &str)] = &[("0", "Game / driver"), ("4", "D"), ("5", "E"), ("6", "F")];
const VSYNC: &[(&str, &str)] = &[("0", "Game / driver"), ("1", "Off"), ("2", "On")];
const LANGUAGE: &[(&str, &str)] = &[
    ("auto", "Auto (system)"), ("en", "English"), ("fr-FR", "French"), ("ru-RU", "Russian"),
    ("zh-CN", "Chinese (simplified)"), ("uk-UA", "Ukrainian"), ("it-IT", "Italian"),
    ("sv-SE", "Swedish"), ("tr-TR", "Turkish"), ("vi-VN", "Vietnamese"),
    ("es-ES", "Spanish"), ("ko-KR", "Korean"),
];
const FLIP: &[(&str, &str)] = &[("auto", "Inherit"), ("on", "On"), ("off", "Off")];
const OPTISCALER: &[(&str, &str)] = &[
    ("", "Mod default"), ("shared", "Both menus"), ("rtxmfg", "MFG Unlocker menu"),
    ("optiscaler", "OptiScaler tab only"),
];
const XEMFG_FRAMES: &[(&str, &str)] = &[("2", "2x"), ("3", "3x"), ("4", "4x"), ("5", "5x"), ("6", "6x")];
const XEMFG_ROUTE: &[(&str, &str)] = &[
    ("auto", "Auto (behind DLSS Frame Generation)"), ("2", "Swap chain takeover"),
];
const ROUNDING: &[(&str, &str)] = &[("0", "At most"), ("1", "Nearest"), ("2", "At least")];
const PACING: &[(&str, &str)] = &[("0", "Auto"), ("1", "On"), ("2", "Off")];
const MULTIPLIER_WITH_OFF: &[(&str, &str)] = &[
    ("1", "Off (1x)"), ("2", "2x"), ("3", "3x"), ("4", "4x"), ("5", "5x"), ("6", "6x"),
];
const DYNAMIC_LIMIT: &[(&str, &str)] = &[
    ("0", "Driver default"), ("2", "Up to 2x"), ("3", "Up to 3x"), ("4", "Up to 4x"),
    ("5", "Up to 5x"), ("6", "Up to 6x"),
];
const SCENE_DLSS_MODE: &[(&str, &str)] = &[
    ("dlaa", "DLAA"), ("quality", "Quality"), ("balanced", "Balanced"),
    ("performance", "Performance"), ("ultra_performance", "Ultra Performance"),
];
const SCENE_OPTI_MODE: &[(&str, &str)] = &[
    ("auto", "Auto (OptiScaler's ratio)"), ("dlaa", "DLAA"), ("quality", "Quality"),
    ("balanced", "Balanced"), ("performance", "Performance"), ("ultra_performance", "Ultra Performance"),
];
const SCENE_MIP_BIAS: &[(&str, &str)] = &[
    ("auto", "Auto"), ("sharp", "Sharp"), ("off", "Off"), ("-0.50", "-0.50"),
    ("-1.00", "-1.00"), ("-1.50", "-1.50"), ("-2.00", "-2.00"), ("-3.00", "-3.00"),
];
const SCENE_LAYER_VIEW: &[(&str, &str)] = &[
    ("off", "Off"), ("depth", "Depth"), ("motion", "Motion vectors"),
    ("check", "Vector check"), ("grid", "Depth, vectors and picture"),
];
const SCENE_OPACITY: &[(&str, &str)] = &[
    ("10", "10%"), ("20", "20%"), ("30", "30%"), ("40", "40%"), ("50", "50%"),
    ("60", "60%"), ("70", "70%"), ("80", "80%"), ("90", "90%"), ("100", "100%"),
];
const DLSS5_STAGE: &[(&str, &str)] = &[
    ("0", "Auto"), ("1", "Before upscaling"), ("2", "After upscaling"), ("3", "Present"),
];
const DLSS5_MODEL: &[(&str, &str)] = &[("0", "Model A"), ("1", "Model B"), ("2", "Model C")];
const KEYBIND_ACTIONS: &[(&str, &str)] = &[
    ("RaiseMultiplier", "Raise multiplier"), ("LowerMultiplier", "Lower multiplier"),
    ("Dynamic", "Dynamic mode"), ("FollowGame", "Follow game"), ("Off", "Off (1x)"),
    ("Mode2x", "Fixed 2x"), ("Mode3x", "Fixed 3x"), ("Mode4x", "Fixed 4x"),
    ("Mode5x", "Fixed 5x"), ("Mode6x", "Fixed 6x"), ("FpsReadout", "FPS readout"),
    ("PinPanel", "Pin panel"), ("DlssPresetNext", "Next DLSS preset"),
    ("DlssPresetPrevious", "Previous DLSS preset"), ("DlssPresetDefault", "Default DLSS preset"),
];

fn field(label: &str, hint: Option<&str>, control: El) -> El {
    let mut c = col()
        .w_full()
        .min_w(0.0)
        .gap(0.0)
        .child(
            text(label.to_uppercase())
                .font(LABEL.tracking(0.44))
                .color(muted()),
        )
        .child(el().h(6.0))
        .child(control);
    if let Some(hint) = hint {
        c = c
            .child(el().h(4.0))
            .child(text(hint).font(SMALL_11).color(dim()).wrap().w_full());
    }
    c
}

fn pair(two: bool, a: El, b: El) -> El {
    if two {
        row()
            .w_full()
            .items_start()
            .gap(20.0)
            .child(a.grow(1.0).shrink().min_w(0.0))
            .child(b.grow(1.0).shrink().min_w(0.0))
    } else {
        col().w_full().gap(16.0).child(a).child(b)
    }
}

pub(super) fn segmented<F>(
    state: &UiState,
    key: &'static str,
    label: &str,
    current: &str,
    options: &'static [(&'static str, &'static str)],
    disabled: bool,
    small: bool,
    action: F,
) -> El
where
    F: Fn(&mut UiState, &str) + Copy + 'static,
{
    let mut strip = row()
        .w_full()
        .gap(0.0)
        .radius(6.0)
        .border(1.0, line())
        .fill(raised())
        .padding(2.0);
    for (value, caption) in options {
        let active = *value == current;
        let mut b = el()
            .key(format!("{key}-{value}"))
            .role("radio")
            .label(*caption)
            .checked(active)
            .focusable(!disabled)
            .grow(1.0)
            .shrink()
            .h(if small { 24.0 } else { 28.0 })
            .center()
            .radius(4.0)
            .fill(if active { elevated() } else { rune::Color::TRANSPARENT })
            .border(1.0, if active { line_strong() } else { rune::Color::TRANSPARENT })
            .child(
                text(*caption)
                    .font(if small { SMALL_MED } else { BUTTON_SMALL })
                    .color(if active { ink() } else { muted() }),
            );
        if !disabled {
            b = b.on_press(move |s: &mut UiState, _tx: &mut Tx| action(s, value));
        } else {
            b = b.disabled(true);
        }
        strip = strip.child(b);
    }
    if disabled {
        strip = strip.opacity(0.45).disabled(true);
    }
    let _ = state;
    let _ = label;
    strip
}

fn radio_group<F>(
    key: &'static str,
    label: &str,
    current: &str,
    options: &'static [(&'static str, &'static str)],
    action: F,
) -> El
where
    F: Fn(&mut UiState, &str) + Copy + 'static,
{
    let mut group = row()
        .key(key)
        .role("radiogroup")
        .label(label)
        .w_full()
        .gaps(6.0, 16.0)
        .flex_wrap()
        .items_center();
    for (value, caption) in options {
        let active = *value == current;
        let marker = if active {
            el()
                .size(11.0, 11.0)
                .radius(5.5)
                .border(1.0, accent())
                .center()
                .child(el().size(5.0, 5.0).radius(2.5).fill(accent()))
        } else {
            el().size(11.0, 11.0).radius(5.5).border(1.0, line_strong())
        };
        group = group.child(
            row()
                .key(format!("{key}-{value}"))
                .role("radio")
                .label(*caption)
                .checked(active)
                .focusable(true)
                .press_on_return()
                .items_center()
                .gap(6.0)
                .py(2.0)
                .on_press(move |s: &mut UiState, _tx: &mut Tx| action(s, value))
                .child(marker)
                .child(
                    text(*caption)
                        .font(BODY_12)
                        .color(if active { ink() } else { muted() }),
                ),
        );
    }
    group
}

pub(super) fn select_field<F>(
    state: &UiState,
    key: &'static str,
    label: &str,
    current: &str,
    display: String,
    options: &'static [(&'static str, &'static str)],
    disabled: bool,
    action: F,
) -> El
where
    F: Fn(&mut UiState, &str) + Copy + 'static,
{
    let _ = state;
    let picked = current.to_string();
    let mut b = el()
        .key(key)
        .role("button")
        .label(format!("{label}: {display}"))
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
        b = b.disabled(true).opacity(0.45);
    } else {
        b = b.on_press(move |_s: &mut UiState, tx: &mut Tx| {
            let menu = PopupMenu::picker(options.iter().copied(), &picked);
            tx.popup_menu(menu, key, move |s: &mut UiState, value: Option<&str>, _tx: &mut Tx| {
                if let Some(value) = value {
                    action(s, value);
                }
            });
        });
    }
    b
}

fn option_label(options: &'static [(&'static str, &'static str)], current: &str) -> String {
    options
        .iter()
        .find(|(value, _)| *value == current)
        .map(|(_, label)| (*label).to_string())
        .unwrap_or_else(|| current.to_string())
}

fn toggle_field<F>(
    key: &'static str,
    label: &str,
    hint: Option<&str>,
    checked: bool,
    disabled: bool,
    action: F,
) -> El
where
    F: Fn(&mut UiState) + Clone + 'static,
{
    let mut sw = el()
        .key(format!("{key}-switch"))
        .role("switch")
        .label(label)
        .checked(checked)
        .focusable(!disabled)
        .w(32.0)
        .h(18.0)
        .radius(9.0)
        .fill(if checked { accent().alpha(0.25) } else { hover() })
        .border(1.0, if checked { accent().alpha(0.5) } else { line() });
    if !disabled {
        sw = sw.on_press(move |s: &mut UiState, _tx: &mut Tx| action(s));
    } else {
        sw = sw.disabled(true).opacity(0.45);
    }
    sw = sw.child(
        el()
            .absolute(if checked { 16.0 } else { 2.0 }, 3.0)
            .size(12.0, 12.0)
            .radius(6.0)
            .fill(if checked { accent() } else { dim() }),
    );
    let mut copy = col()
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .gap(2.0)
        .child(text(label).font(BODY).color(ink()));
    if let Some(hint) = hint {
        copy = copy.child(text(hint).font(SMALL_11).color(dim()).wrap().w_full());
    }
    if disabled {
        copy = copy.opacity(0.45);
    }
    row()
        .key(key)
        .w_full()
        .gap(16.0)
        .items_start()
        .child(copy)
        .child(sw)
}

fn number_field(state: &UiState, key: &'static str, label: &str, field: NumField, disabled: bool) -> El {
    let mut input = text_input(field.edit(&state.settings), BODY.mono())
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
            settings_state::apply_number_edit(s);
            field.edit_mut(&mut s.settings)
        });
    if disabled {
        input = input.disabled(true).opacity(0.45);
    }
    input
}

pub(super) fn capture_control<F>(
    key: String,
    value: String,
    label: String,
    listening: bool,
    target: CaptureTarget,
    disabled: bool,
    clear: F,
) -> El
where
    F: Fn(&mut UiState) + Clone + 'static,
{
    let shown = if listening {
        if matches!(target, CaptureTarget::Keybind(_)) {
            "Press a key or mouse 4/5...".to_string()
        } else {
            "Press a key...".to_string()
        }
    } else if value.is_empty() {
        "Not set".to_string()
    } else if matches!(target, CaptureTarget::ToggleKey) {
        keys::vk_label(&value)
    } else {
        keys::combo_label(&value)
    };
    let target_for_button = target.clone();
    let mut button = el()
        .key(key.clone())
        .role("button")
        .label(format!("{label}: {shown}"))
        .focusable(!disabled)
        .press_on_return()
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .h(32.0)
        .px(8.0)
        .gap(6.0)
        .items_center()
        .radius(5.0)
        .fill(if listening { accent().alpha(0.06) } else { elevated() })
        .border(1.0, if listening { accent().alpha(0.6) } else { line() })
        .child(icons::glyph(
            icons::KEYROUND,
            12.0,
            if listening { accent() } else { dim() },
        ))
        .child(
            text(shown)
                .font(BODY.mono())
                .color(if listening { accent() } else { ink() })
                .grow(1.0)
                .shrink()
                .truncate(),
        );
    if disabled {
        button = button.disabled(true).opacity(0.45);
    } else {
        button = button.on_press(move |s: &mut UiState, _tx: &mut Tx| {
            if s.settings.capture.is_some() {
                settings_state::cancel_capture(s, "Capture cancelled.");
            } else {
                settings_state::begin_capture(s, target_for_button.clone());
            }
        });
    }
    let mut line = row().w_full().gap(8.0).items_center().child(button);
    if !value.is_empty() && !listening {
        line = line.child(
            widgets::button(format!("{key}-clear"), "Clear", ButtonKind::Ghost, true, disabled)
                .on_press(move |s: &mut UiState, _tx: &mut Tx| clear(s)),
        );
    }
    line
}

fn file_flag(label: &str, present: bool) -> El {
    row()
        .gap(4.0)
        .items_center()
        .child(icons::glyph(
            if present { icons::CHECK } else { icons::MINUS },
            11.0,
            if present { accent().alpha(0.8) } else { dim() },
        ))
        .child(
            text(format!("{label} {}", if present { "found" } else { "missing" }))
                .font(SMALL_11)
                .color(if present { muted() } else { dim() }),
        )
}

pub fn view(
    state: &UiState,
    cx: &mut Cx<UiState>,
    rail_w: f32,
    game: &GameEntry,
) -> El {
    let base = col().key("settings-view").w_full().grow(1.0).min_h(0.0);
    if state.settings.loading && state.settings.form.is_none() {
        let mut sk = col().w_full().gap(12.0).padding(16.0);
        for (i, h) in [12.0, 112.0, 82.0, 96.0].into_iter().enumerate() {
            sk = sk.child(el().key(format!("settings-skeleton-{i}")).w_full().h(h).radius(5.0).fill(hover().alpha(0.6)));
        }
        return base.child(sk);
    }
    if let Some(error) = &state.settings.error {
        if state.settings.form.is_none() {
            let id = game.id.clone();
            return base.child(
                el().w_full().padding(16.0).child(widgets::callout(
                    Tone::Danger,
                    col().gap(8.0).w_full()
                        .child(text(format!("Could not read the settings for this game: {error}")).font(BODY).color(muted()).wrap().w_full())
                        .child(row().child(widgets::button("settings-retry", "Try again", ButtonKind::Secondary, true, false).on_press(move |s: &mut UiState, _tx: &mut Tx| settings_state::load_settings(s, &id)))),
                )),
            );
        }
    }
    let Some(form) = state.settings.form.as_ref() else {
        return base;
    };
    let compact = cx.window_size().0 < 700.0;
    let two = cx.window_size().0 - rail_w >= 672.0;

    let mut body = col().w_full().max_w(900.0).gap(12.0);

    let mut flags = row().w_full().gap(16.0).items_center();
    if !compact {
        flags = flags
            .child(file_flag("control file", form.has_control_file))
            .child(file_flag("ini file", form.has_ini_file))
            .child(text("MFG-Unlocker folder, or legacy files").font(SMALL_11).color(dim()));
    }
    flags = flags
        .child(el().grow(1.0))
        .child(
            widgets::button("settings-guided-setup", "Guided setup", ButtonKind::Ghost, true, false)
                .on_press(|s: &mut UiState, _tx: &mut Tx| wizard_state::open(s)),
        );
    body = body.child(flags);

    body = body.child(frame_section(state, form, two));
    body = body.child(dlss_presets_section(state, form, two));
    body = body.child(scene_feed_section(state, form, two));
    body = body.child(menu_section(state, form, two));
    body = body.child(compat_section(state, form, two));
    body = body.child(diagnostics_section(form, two));
    body = body.child(xemfg_section(state, form, two));
    body = body.child(keybinds_section(state, form, two));
    body = body.child(dlss5_section(state, form, game, two));

    let scroll = col()
        .key("settings-scroll")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec { stick_bottom: false })
        .child(
            row()
                .w_full()
                .justify_center()
                .child(el().w_full().max_w(900.0).px(16.0).py(14.0).child(body)),
        );

    let mut view = base.child(scroll);
    let show_bar = state.settings.dirty()
        || !state.settings.warnings.is_empty()
        || state.settings.save_error.is_some();
    if show_bar {
        let mut bar = col().w_full().gap(8.0).px(16.0).py(8.0).fill(elevated());
        if let Some(error) = &state.settings.save_error {
            bar = bar.child(widgets::callout(Tone::Danger, text(error.clone()).font(SMALL).color(muted()).wrap().w_full()));
        }
        for warning in &state.settings.warnings {
            bar = bar.child(widgets::callout(Tone::Warn, text(warning.clone()).font(SMALL).color(muted()).wrap().w_full()));
        }
        let status = if state.settings.dirty() {
            "Unsaved changes"
        } else if state.settings.save_error.is_some() {
            "Save failed"
        } else {
            "Applied with warnings"
        };
        let mut buttons = row().gap(8.0).items_center();
        if state.settings.dirty() {
            buttons = buttons
                .child(widgets::button_with_icon("settings-revert", "Revert", ButtonKind::Ghost, true, state.settings.saving, Some(icons::glyph(icons::ROTATECCW, 12.0, ink()))).on_press(|s: &mut UiState, _tx: &mut Tx| settings_state::revert_settings(s)))
                .child(widgets::button_with_icon("settings-save", "Save", ButtonKind::Primary, true, state.settings.saving, Some(icons::glyph(icons::SAVE, 12.0, accent_ink()))).on_press(|s: &mut UiState, _tx: &mut Tx| settings_state::save_settings(s)));
        } else {
            buttons = buttons.child(widgets::button("settings-dismiss", "Dismiss", ButtonKind::Ghost, true, false).on_press(|s: &mut UiState, _tx: &mut Tx| settings_state::dismiss_settings(s)));
        }
        bar = bar.child(
            row().w_full().justify_between().gap(12.0).items_center()
                .child(text(status).font(SMALL_11).color(dim()))
                .child(buttons),
        );
        view = view.child(hairline(line()).w_full()).child(bar);
    }
    view
}

fn frame_section(state: &UiState, form: &GameSettings, two: bool) -> El {
    let family = state.scan.as_ref().map(|scan| scan.gpu.family.as_str()).unwrap_or("");
    let _ = family;
    let multiplier_choices = MULTIPLIER_WITH_OFF;
    let mode_choices = MODE;
    let multiplier_hint = if form.mode == "fixed" {
        "Generated frames per real frame."
    } else if form.mode == "follow" {
        "Follow mode reads the game's own multiplier, so this stays unused."
    } else {
        "Dynamic mode picks the multiplier itself, so this stays unused."
    };
    let custom_hint = if form.dynamic_lock_to_refresh_rate {
        "The refresh rate is used while the lock is on."
    } else {
        "30 to 1000."
    };
    let reflex_hint = if form.mode == "dynamic" {
        "Not used in dynamic mode: the dynamic target owns the frame rate."
    } else {
        "0 leaves the game's own limiter alone."
    };

    let mode = field(
        "Mode",
        Some("Follow leaves the choice to the game, fixed holds one multiplier, dynamic chases a target frame rate."),
        segmented(state, "settings-mode", "Frame generation mode", &form.mode, mode_choices, false, false, |s, value| {
            if let Some(f) = &mut s.settings.form {
                f.mode = value.to_string();
            }
        }),
    );
    let multiplier = field(
        "Multiplier",
        Some(multiplier_hint),
        segmented(state, "settings-multiplier", "Multiplier", &form.multiplier.to_string(), multiplier_choices, form.mode != "fixed", false, |s, value| {
            if let Some(f) = &mut s.settings.form {
                f.multiplier = value.parse().unwrap_or(2);
            }
        }),
    );

    let mut dynamic_header = row().w_full().justify_between().gap(8.0).items_center()
        .child(text("DYNAMIC TARGET").font(LABEL.tracking(0.44)).color(muted()));
    if form.mode != "dynamic" {
        dynamic_header = dynamic_header.child(text("only used in dynamic mode").font(MICRO).color(dim()));
    }
    let lock = toggle_field("settings-lock-refresh", "Lock to refresh rate", Some("Aim at the current display refresh rate."), form.dynamic_lock_to_refresh_rate, form.mode != "dynamic", |s| {
        if let Some(f) = &mut s.settings.form { f.dynamic_lock_to_refresh_rate = !f.dynamic_lock_to_refresh_rate; }
    });
    let custom = field(
        "Custom target FPS",
        Some(custom_hint),
        number_field(state, "settings-custom-fps", "Custom target FPS", NumField::CustomFps, form.mode != "dynamic" || form.dynamic_lock_to_refresh_rate),
    );
    let dynamic_max = field(
        "Dynamic maximum",
        Some("Caps NVIDIA Dynamic MFG while the game runs. Driver default uses the NVIDIA app's limit."),
        select_field(state, "settings-dynamic-max", "Dynamic maximum", &form.dynamic_max_multiplier.to_string(), option_label(DYNAMIC_LIMIT, &form.dynamic_max_multiplier.to_string()), DYNAMIC_LIMIT, form.mode != "dynamic", |s, value| {
            if let Some(f) = &mut s.settings.form { f.dynamic_max_multiplier = value.parse().unwrap_or(0); }
        }),
    );
    let dynamic_box = el().w_full().px(12.0).py(10.0).radius(5.0).border(1.0, line()).fill(bg().alpha(0.4))
        .child(col().w_full().gap(8.0).child(dynamic_header).child(pair(two, lock, custom)).child(dynamic_max));

    let gpreset = field(
        "DLSS-G preset",
        Some("Preset C needs DLSS-G 310.9.16 or newer."),
        radio_group("settings-dlssg", "DLSS-G preset", &form.dlssg_preset.to_string(), DLSS_G, |s, value| {
            if let Some(f) = &mut s.settings.form { f.dlssg_preset = value.parse().unwrap_or(0); }
        }),
    );
    let vsync = field(
        "V-Sync",
        None,
        select_field(state, "settings-vsync", "V-Sync", &form.vsync_mode.to_string(), option_label(VSYNC, &form.vsync_mode.to_string()), VSYNC, false, |s, value| {
            if let Some(f) = &mut s.settings.form { f.vsync_mode = value.parse().unwrap_or(0); }
        }),
    );
    let reflex = field(
        "Reflex FPS limit",
        Some(reflex_hint),
        number_field(state, "settings-reflex", "Reflex FPS limit", NumField::ReflexFps, form.mode == "dynamic"),
    );

    let content = col().w_full().gap(16.0)
        .child(pair(two, mode, multiplier))
        .child(dynamic_box)
        .child(pair(two, gpreset, vsync))
        .child(reflex);
    widgets::section("Frame generation", None, content)
}

fn dlss_presets_section(_state: &UiState, form: &GameSettings, two: bool) -> El {
    let sr = field(
        "Super Resolution",
        Some("K has the best image quality, J is the same model with a little less ghosting and more flicker, L and M are the newer models meant for Ultra Performance and Performance."),
        radio_group("settings-dlss-sr", "Super Resolution preset", &form.dlss_sr_preset.to_string(), DLSS_SR, |s, value| {
            if let Some(f) = &mut s.settings.form { f.dlss_sr_preset = value.parse().unwrap_or(0); }
        }),
    );
    let rr = field(
        "Ray Reconstruction",
        Some("D is the first transformer model, E the newer one that games with a depth of field guide need, F is the second generation model and needs driver 580 or newer."),
        radio_group("settings-dlss-rr", "Ray Reconstruction preset", &form.dlss_rr_preset.to_string(), DLSS_RR, |s, value| {
            if let Some(f) = &mut s.settings.form { f.dlss_rr_preset = value.parse().unwrap_or(0); }
        }),
    );
    let content = col().w_full().gap(0.0)
        .child(pair(two, sr, rr))
        .child(el().h(12.0))
        .child(text("These apply live, but only in DX12 games.").font(SMALL_11).color(dim()).wrap().w_full());
    widgets::section("DLSS presets", Some(text("DX12 only").font(MICRO).color(dim())), content)
}

fn scene_feed_section(state: &UiState, form: &GameSettings, two: bool) -> El {
    let off = !form.scene_feed_enabled;
    let enabled = toggle_field("settings-scene-enabled", "Scene feed", Some("Adds frame generation in 64-bit DirectX 11, DirectX 12 and Vulkan games that do not ship it. RTX cards also get DLSS and DLAA where supported; 2D games use frame generation only. Changes to this switch apply after restarting the game."), form.scene_feed_enabled, false, |s| {
        if let Some(f) = &mut s.settings.form { f.scene_feed_enabled = !f.scene_feed_enabled; }
    });
    let vulkan = toggle_field("settings-scene-vulkan", "Vulkan scene feed", Some("Routes Vulkan games through the scene feed, including DirectX 8 and 9 games running on DXVK. Applies at the next game start. Turn it off to leave Vulkan games alone."), form.scene_feed_bridge_vulkan, off, |s| {
        if let Some(f) = &mut s.settings.form { f.scene_feed_bridge_vulkan = !f.scene_feed_bridge_vulkan; }
    });
    let dlss = toggle_field("settings-scene-dlss", "DLSS Super Resolution / DLAA", Some("Upscale the finished frame with DLSS when the scene feed carries it. Applies while the game runs."), form.scene_feed_dlss, off, |s| {
        if let Some(f) = &mut s.settings.form { f.scene_feed_dlss = !f.scene_feed_dlss; }
    });
    let jitter = toggle_field("settings-scene-jitter", "Sub-pixel jitter", Some("Moves the game's viewport by a fraction of a pixel while DLSS runs. Turn it off if the picture shakes."), form.scene_feed_jitter, off, |s| {
        if let Some(f) = &mut s.settings.form { f.scene_feed_jitter = !f.scene_feed_jitter; }
    });
    let dlss_mode = field(
        "DLSS quality",
        Some("DLAA runs at the game's own size. The other modes upscale from a lower resolution. Performance is the default for games without their own DLSS setting."),
        select_field(state, "settings-scene-mode", "DLSS quality", &form.scene_feed_dlss_mode, option_label(SCENE_DLSS_MODE, &form.scene_feed_dlss_mode), SCENE_DLSS_MODE, off, |s, value| {
            if let Some(f) = &mut s.settings.form { f.scene_feed_dlss_mode = value.to_string(); }
        }),
    );
    let mip_bias = field(
        "Texture mip bias",
        Some("Auto keeps textures as sharp as they are at the output size. Sharp adds detail, with more shimmer. A negative value is applied as it is while DLSS upscales."),
        select_field(state, "settings-scene-mip", "Texture mip bias", &form.scene_feed_mip_bias, option_label(SCENE_MIP_BIAS, &form.scene_feed_mip_bias), SCENE_MIP_BIAS, off, |s, value| {
            if let Some(f) = &mut s.settings.form { f.scene_feed_mip_bias = value.to_string(); }
        }),
    );
    let layer_view = field(
        "Layer view",
        Some("Draws the depth, motion vectors, or their check over the frame. The grid shows all three beside the picture. Useful for diagnosing a broken frame."),
        select_field(state, "settings-scene-layer", "Layer view", &form.scene_feed_layer_view, option_label(SCENE_LAYER_VIEW, &form.scene_feed_layer_view), SCENE_LAYER_VIEW, off, |s, value| {
            if let Some(f) = &mut s.settings.form { f.scene_feed_layer_view = value.to_string(); }
        }),
    );
    let opacity_current = form.scene_feed_layer_view_opacity.to_string();
    let layer_opacity = field(
        "Layer view opacity",
        Some("How much of the view covers the frame. The depth, vector and picture grid is always opaque."),
        select_field(state, "settings-scene-opacity", "Layer view opacity", &opacity_current, option_label(SCENE_OPACITY, &opacity_current), SCENE_OPACITY, off, |s, value| {
            if let Some(f) = &mut s.settings.form { f.scene_feed_layer_view_opacity = value.parse().unwrap_or(100); }
        }),
    );
    let layer_hudless = toggle_field("settings-scene-layer-hudless", "Keep layer view out of generated frames", Some("Gives the frame generator the picture from before the view, so the diagnostic view stays still in generated frames."), form.scene_feed_layer_view_hudless, off, |s| {
        if let Some(f) = &mut s.settings.form { f.scene_feed_layer_view_hudless = !f.scene_feed_layer_view_hudless; }
    });
    let opti_mode = field(
        "OptiScaler DLSS quality",
        Some("Auto follows OptiScaler's own ratio and global overrides. A fixed choice applies only to this scene feed."),
        select_field(state, "settings-scene-opti-mode", "OptiScaler DLSS quality", &form.scene_feed_opti_dlss_mode, option_label(SCENE_OPTI_MODE, &form.scene_feed_opti_dlss_mode), SCENE_OPTI_MODE, off, |s, value| {
            if let Some(f) = &mut s.settings.form { f.scene_feed_opti_dlss_mode = value.to_string(); }
        }),
    );
    let upscale_only = toggle_field("settings-scene-upscale-only", "OptiScaler upscaling only", Some("Sends the scene feed to OptiScaler's upscaler without its frame generation. Tick before starting the game."), form.scene_feed_opti_upscale_only, off, |s| {
        if let Some(f) = &mut s.settings.form { f.scene_feed_opti_upscale_only = !f.scene_feed_opti_upscale_only; }
    });
    let motion_blur = toggle_field("settings-scene-motion-blur", "Keep game motion blur", Some("Off leaves the game's motion blur out while the scene feed is running. On keeps it as the game draws it."), form.scene_feed_game_motion_blur, off, |s| {
        if let Some(f) = &mut s.settings.form { f.scene_feed_game_motion_blur = !f.scene_feed_game_motion_blur; }
    });
    let taa = toggle_field("settings-scene-taa", "Keep game temporal anti-aliasing", Some("Off skips the game's own temporal anti-aliasing while the scene feed's DLSS runs. On keeps it."), form.scene_feed_game_taa, off, |s| {
        if let Some(f) = &mut s.settings.form { f.scene_feed_game_taa = !f.scene_feed_game_taa; }
    });
    let game_speed = toggle_field("settings-scene-game-speed", "Hold game at 60 FPS", Some("Keeps games whose physics follow their frame rate at 60 FPS so they do not speed up. Frame generation adds frames on top. Used in games such as Fallout 4 and Skyrim; leave on unless another mod already manages their speed."), form.scene_feed_game_speed, off, |s| {
        if let Some(f) = &mut s.settings.form { f.scene_feed_game_speed = !f.scene_feed_game_speed; }
    });
    let content = col().w_full().gap(16.0)
        .child(enabled)
        .child(vulkan)
        .child(pair(two, dlss, jitter))
        .child(pair(two, dlss_mode, mip_bias))
        .child(pair(two, layer_view, layer_opacity))
        .child(layer_hudless)
        .child(pair(two, opti_mode, upscale_only))
        .child(pair(two, motion_blur, taa))
        .child(game_speed);
    widgets::section("Scene feed", Some(text("DLSS without a game integration").font(MICRO).color(dim())), content)
}

fn menu_section(state: &UiState, form: &GameSettings, two: bool) -> El {
    let language = field(
        "Language",
        None,
        select_field(state, "settings-language", "Language", &form.language, option_label(LANGUAGE, &form.language), LANGUAGE, false, |s, value| {
            if let Some(f) = &mut s.settings.form { f.language = value.to_string(); }
        }),
    );
    let key_hint = if !form.toggle_key.trim().is_empty() && !keys::is_vk_code(&form.toggle_key) {
        "This is not a virtual key code; click and press a key to replace it."
    } else {
        "Click, then press one key. Empty keeps the mod's default (Backspace)."
    };
    let hotkey = field(
        "Menu hotkey",
        Some(key_hint),
        capture_control("settings-toggle-key".to_string(), form.toggle_key.clone(), "Menu hotkey".to_string(), state.settings.capture == Some(CaptureTarget::ToggleKey), CaptureTarget::ToggleKey, false, |s| {
            if let Some(f) = &mut s.settings.form { f.toggle_key.clear(); }
        }),
    );
    let layout = field(
        "Layout scale",
        Some("Leave empty for the menu's default scale."),
        text_input(&state.settings.layout_scale, BODY.mono())
            .key("settings-layout")
            .label("Layout scale")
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
                settings_state::apply_number_edit(s);
                &mut s.settings.layout_scale
            }),
    );
    let pinned_fps = toggle_field("settings-pinned-fps", "Pinned FPS", Some("Keep the frame rate readout visible in the overlay."), form.pinned_fps, false, |s| {
        if let Some(f) = &mut s.settings.form { f.pinned_fps = !f.pinned_fps; }
    });
    let pinned_latency = toggle_field("settings-pinned-latency", "Pinned latency", Some("A latency row under the FPS readout, with its own pin. DX12 and Vulkan only."), form.pinned_latency, false, |s| {
        if let Some(f) = &mut s.settings.form { f.pinned_latency = !f.pinned_latency; }
    });
    let latency_monitor = toggle_field("settings-latency-monitor", "Latency monitor", Some("Off hides the latency readout entirely."), form.latency_monitor, false, |s| {
        if let Some(f) = &mut s.settings.form { f.latency_monitor = !f.latency_monitor; }
    });
    let content = col().w_full().gap(16.0)
        .child(pair(two, language, hotkey))
        .child(pair(two, layout, pinned_fps))
        .child(pair(two, pinned_latency, latency_monitor));
    widgets::section("Menu", None, content)
}

fn compat_section(state: &UiState, form: &GameSettings, two: bool) -> El {
    let flip_current = match form.rtx30_flip_metering {
        None => "auto",
        Some(true) => "on",
        Some(false) => "off",
    };
    let flip = field(
        "RTX 30 flip metering",
        Some("Inherit leaves the mod's own default in place."),
        segmented(state, "settings-flip", "RTX 30 flip metering", flip_current, FLIP, false, false, |s, value| {
            if let Some(f) = &mut s.settings.form {
                f.rtx30_flip_metering = match value { "on" => Some(true), "off" => Some(false), _ => None };
            }
        }),
    );
    let gpu_override = toggle_field("settings-gpu-name", "GPU name override", Some("Changes the adapter name the game reads."), form.gpu_name_override, false, |s| {
        if let Some(f) = &mut s.settings.form { f.gpu_name_override = !f.gpu_name_override; }
    });
    let opti_current = form.opti_scaler_ui.as_deref().unwrap_or("");
    let opti = field(
        "OptiScaler menu",
        Some("Who owns the in-game menu when OptiScaler is installed. Mod default hides this menu once OptiScaler offers its plugin tab."),
        select_field(state, "settings-optiscaler-ui", "OptiScaler menu", opti_current, option_label(OPTISCALER, opti_current), OPTISCALER, false, |s, value| {
            if let Some(f) = &mut s.settings.form {
                f.opti_scaler_ui = if value.is_empty() { None } else { Some(value.to_string()) };
            }
        }),
    );
    let mut content = col()
        .w_full()
        .gap(0.0)
        .child(pair(two, flip, gpu_override))
        .child(el().h(16.0))
        .child(opti);
    if form.gpu_name_override {
        content = content.child(el().h(12.0)).child(widgets::callout(
            Tone::Warn,
            text("The game will see an RTX 4090 instead of your actual GPU.").font(SMALL).color(muted()).wrap().w_full(),
        ));
    }
    widgets::section("Compatibility", None, content)
}

fn diagnostics_section(form: &GameSettings, two: bool) -> El {
    let interval = toggle_field("settings-interval-logging", "Interval logging", Some("Per-frame timing lines in the mod's log. RTX 40 and 50 keep it on regardless."), form.interval_logging, false, |s| {
        if let Some(f) = &mut s.settings.form { f.interval_logging = !f.interval_logging; }
    });
    let debug = toggle_field("settings-generated-debug", "Generated-only debug", None, form.generated_only_debug, false, |s| {
        if let Some(f) = &mut s.settings.form { f.generated_only_debug = !f.generated_only_debug; }
    });
    let log = toggle_field("settings-write-log", "Write log file", Some("The mod's runtime log. Applies at the next game start."), form.write_log_file, false, |s| {
        if let Some(f) = &mut s.settings.form { f.write_log_file = !f.write_log_file; }
    });
    let probe = toggle_field("settings-latency-probe", "Latency probe", Some("Records latency events to a csv beside the log, up to 512 MB."), form.latency_probe, false, |s| {
        if let Some(f) = &mut s.settings.form { f.latency_probe = !f.latency_probe; }
    });
    widgets::section("Diagnostics", None, col().w_full().gap(16.0).child(pair(two, interval, debug)).child(pair(two, log, probe)))
}

fn xemfg_section(state: &UiState, form: &GameSettings, two: bool) -> El {
    let standalone = toggle_field("settings-xemfg-standalone", "XeMFG standalone", Some("Runs XeSS frame generation without OptiScaler. Needs Intel's runtime in RTXMFG-XeSS beside the mod."), form.xemfg_standalone, false, |s| {
        if let Some(f) = &mut s.settings.form { f.xemfg_standalone = !f.xemfg_standalone; }
    });
    let block_hudless = toggle_field("settings-xemfg-block-hudless", "Block HUD-less image", Some("DirectX 12 XeMFG ignores the game's HUD-less image on both presentation routes. Try it if menus or the cursor move at the base frame rate. The default is off."), form.xemfg_block_hudless, false, |s| {
        if let Some(f) = &mut s.settings.form { f.xemfg_block_hudless = !f.xemfg_block_hudless; }
    });
    let up_to = field(
        "Up to",
        Some("Fixed when XeMFG runs behind the game's own DLSS Frame Generation."),
        select_field(state, "settings-xemfg-frames", "Up to", &form.xemfg_frames.to_string(), format!("{}x", form.xemfg_frames), XEMFG_FRAMES, false, |s, value| {
            if let Some(f) = &mut s.settings.form { f.xemfg_frames = value.parse().unwrap_or(2); }
        }),
    );
    let route_current = if form.xemfg_streamline == Some(2) { "2" } else { "auto" };
    let route = field(
        "Standalone route",
        Some("Auto runs behind the game's own DLSS Frame Generation in DirectX 12 games, where the frame count is fixed; takeover always takes the swap chain over."),
        select_field(state, "settings-xemfg-route", "Standalone route", route_current, option_label(XEMFG_ROUTE, route_current), XEMFG_ROUTE, false, |s, value| {
            if let Some(f) = &mut s.settings.form { f.xemfg_streamline = if value == "2" { Some(2) } else { None }; }
        }),
    );
    let dynamic = toggle_field("settings-xemfg-dynamic", "Dynamic", Some("Chases the dynamic target instead of a fixed count. Not used behind DLSS Frame Generation."), form.xemfg_dynamic, false, |s| {
        if let Some(f) = &mut s.settings.form { f.xemfg_dynamic = !f.xemfg_dynamic; }
    });
    let target = field(
        "Dynamic target FPS",
        Some("0 follows the refresh rate. Also the FPS limit when used as a cap. Not used behind DLSS Frame Generation."),
        number_field(state, "settings-xemfg-target", "Dynamic target FPS", NumField::XemfgTarget, false),
    );
    let rounding = field(
        "Rounding",
        Some("How the dynamic count rounds toward the target."),
        select_field(state, "settings-xemfg-rounding", "Rounding", &form.xemfg_rounding.to_string(), option_label(ROUNDING, &form.xemfg_rounding.to_string()), ROUNDING, false, |s, value| {
            if let Some(f) = &mut s.settings.form { f.xemfg_rounding = value.parse().unwrap_or(1); }
        }),
    );
    let flip_queue = field(
        "Flip queue",
        Some("Paces each batch evenly. Off returns to the older pacing."),
        select_field(state, "settings-xemfg-flipqueue", "Flip queue", &form.xemfg_flip_queue.to_string(), option_label(PACING, &form.xemfg_flip_queue.to_string()), PACING, false, |s, value| {
            if let Some(f) = &mut s.settings.form { f.xemfg_flip_queue = value.parse().unwrap_or(0); }
        }),
    );
    let allow1x = toggle_field("settings-xemfg-allow1x", "Allow 1x", Some("Lets dynamic turn frame generation off."), form.xemfg_allow1x, false, |s| {
        if let Some(f) = &mut s.settings.form { f.xemfg_allow1x = !f.xemfg_allow1x; }
    });
    let cap = toggle_field("settings-xemfg-cap", "Use target as cap", Some("Holds the frame rate at the target with the FPS limit."), form.xemfg_target_as_cap, false, |s| {
        if let Some(f) = &mut s.settings.form { f.xemfg_target_as_cap = !f.xemfg_target_as_cap; }
    });
    let pacing = field(
        "Latency pacing",
        Some("Auto uses the driver's flip metering where it is offered."),
        select_field(state, "settings-latency-pacing", "Latency pacing", &form.latency_pacing.to_string(), option_label(PACING, &form.latency_pacing.to_string()), PACING, false, |s, value| {
            if let Some(f) = &mut s.settings.form { f.latency_pacing = value.parse().unwrap_or(0); }
        }),
    );
    let content = col().w_full().gap(16.0)
        .child(pair(two, standalone, block_hudless))
        .child(pair(two, up_to, route))
        .child(pair(two, dynamic, target))
        .child(pair(two, rounding, flip_queue))
        .child(pair(two, allow1x, cap))
        .child(pacing);
    widgets::section("XeMFG", Some(text("experimental").font(MICRO).color(dim())), content)
}

fn keybinds_section(state: &UiState, form: &GameSettings, two: bool) -> El {
    let mut cells = Vec::new();
    for (action, caption) in KEYBIND_ACTIONS {
        let value = form.keybinds.get(*action).cloned().unwrap_or_default();
        let target = CaptureTarget::Keybind((*action).to_string());
        let listening = state.settings.capture.as_ref() == Some(&target);
        let action_owned = action.to_string();
        let clear_action = action_owned.clone();
        let control = capture_control(
            format!("keybind-{action}"),
            value,
            (*caption).to_string(),
            listening,
            target,
            false,
            move |s: &mut UiState| {
                if let Some(f) = &mut s.settings.form {
                    f.keybinds.remove(&clear_action);
                }
            },
        );
        cells.push(
            row().w_full().gap(12.0).items_center()
                .child(text(*caption).font(BODY).color(ink()).shrink())
                .child(el().grow(1.0).shrink().min_w(0.0).child(control)),
        );
        let _ = action_owned;
    }
    let mut keys_col = col().w_full().gap(10.0);
    if two {
        let mut index = 0;
        while index < cells.len() {
            let mut line = row().w_full().gap(20.0).items_center();
            line = line.child(cells[index].clone().grow(1.0).shrink().min_w(0.0));
            if index + 1 < cells.len() {
                line = line.child(cells[index + 1].clone().grow(1.0).shrink().min_w(0.0));
            } else {
                line = line.child(el().grow(1.0));
            }
            keys_col = keys_col.child(line);
            index += 2;
        }
    } else {
        for cell in cells {
            keys_col = keys_col.child(cell);
        }
    }
    let show_note = toggle_field("settings-show-note", "Show on-screen note", None, form.show_note, false, |s| {
        if let Some(f) = &mut s.settings.form { f.show_note = !f.show_note; }
    });
    let content = col().w_full().gap(0.0)
        .child(text("Keys apply in the mod's own menu. Unbound actions stay unbound.").font(SMALL_11).color(dim()).wrap().w_full())
        .child(el().h(12.0))
        .child(keys_col)
        .child(el().h(16.0))
        .child(show_note);
    widgets::section("Keybinds", None, content)
}

fn dlss5_section(state: &UiState, form: &GameSettings, game: &GameEntry, two: bool) -> El {
    if !game.compat.has_dlss5 {
        return el().w_full().max_w(520.0).child(widgets::callout(
            Tone::Info,
            text("DLSS 5 needs the nvngx_dlssnr.dll provider beside the game executable. Once it is there, the mod's own menu shows this tab.")
                .font(BODY).color(muted()).wrap().w_full(),
        ));
    }
    let off = !form.dlss5;
    let enable = toggle_field("dlss5-enable", "Enable DLSS 5", Some("Adds the DLSS 5 look on top of the game's image."), form.dlss5, false, |s| {
        if let Some(f) = &mut s.settings.form { f.dlss5 = !f.dlss5; }
    });
    let stage = field(
        "Hook stage",
        Some("Where the pass hooks into the frame. Auto lets the mod decide."),
        select_field(state, "dlss5-stage", "Hook stage", &form.dlss5_hook_stage.to_string(), option_label(DLSS5_STAGE, &form.dlss5_hook_stage.to_string()), DLSS5_STAGE, off, |s, value| {
            if let Some(f) = &mut s.settings.form { f.dlss5_hook_stage = value.parse().unwrap_or(0); }
        }),
    );
    let model = field(
        "Model",
        Some("The network model the look runs on."),
        select_field(state, "dlss5-model", "Model", &form.dlss5_model.to_string(), option_label(DLSS5_MODEL, &form.dlss5_model.to_string()), DLSS5_MODEL, off, |s, value| {
            if let Some(f) = &mut s.settings.form { f.dlss5_model = value.parse().unwrap_or(0); }
        }),
    );
    let overall = field(
        "Overall intensity",
        Some("Strength of the whole effect. 0 leaves the image untouched."),
        number_field(state, "dlss5-overall", "Overall intensity", NumField::Dlss5Overall, off),
    );
    let structure = field(
        "Structure intensity",
        Some("How strongly edges and fine detail are reworked."),
        number_field(state, "dlss5-structure", "Structure intensity", NumField::Dlss5Structure, off),
    );
    let tone = field(
        "Tone intensity",
        Some("How strongly colour and contrast are reworked."),
        number_field(state, "dlss5-tone", "Tone intensity", NumField::Dlss5Tone, off),
    );
    let character = field(
        "Character intensity",
        Some("How strongly faces and skin are reworked. -1 follows Structure."),
        number_field(state, "dlss5-character", "Character intensity", NumField::Dlss5Character, off),
    );
    let resolution = field(
        "Resolution scale",
        Some("Percent of the frame the network runs at. Lower is cheaper on the GPU."),
        number_field(state, "dlss5-scale", "Resolution scale", NumField::Dlss5Resolution, off || form.dlss5_resolution_scale_auto),
    );
    let auto_scale = toggle_field("dlss5-auto-scale", "Auto scale", Some("Lets the mod pick the scale from the current load."), form.dlss5_resolution_scale_auto, off, |s| {
        if let Some(f) = &mut s.settings.form { f.dlss5_resolution_scale_auto = !f.dlss5_resolution_scale_auto; }
    });
    let half_rate = toggle_field("dlss5-half-rate", "Half rate", Some("Runs the network every other evaluation to save GPU time."), form.dlss5_boost, off, |s| {
        if let Some(f) = &mut s.settings.form { f.dlss5_boost = !f.dlss5_boost; }
    });
    let passes = field(
        "Pass count",
        Some("Networks chained one after another. More passes cost more."),
        number_field(state, "dlss5-passes", "Pass count", NumField::Dlss5Passes, off),
    );
    let main = widgets::section(
        "DLSS 5",
        None,
        col().w_full().gap(16.0)
            .child(enable)
            .child(pair(two, stage, model))
            .child(pair(two, overall, structure))
            .child(pair(two, tone, character))
            .child(pair(two, resolution, auto_scale))
            .child(pair(two, half_rate, passes)),
    );
    let presets = dlss5_presets_section(state, two);
    let tail = text("The advanced pass, blend and halo keys stay in the mod's own menu. This tab carries the main look and the share codes.")
        .font(SMALL).color(dim()).wrap().w_full();
    col().w_full().gap(12.0).child(main).child(presets).child(tail)
}

fn dlss5_presets_section(state: &UiState, _two: bool) -> El {
    let busy = state.settings.presets_busy.is_some();
    let mut list = col().w_full().gap(3.0);
    if state.settings.presets_loading {
        list = list.child(el().w_full().h(56.0).radius(5.0).fill(hover().alpha(0.6)));
    } else if let Some(error) = &state.settings.presets_error {
        list = list.child(widgets::callout(Tone::Danger, text(format!("Could not list the presets: {error}")).font(SMALL).color(muted()).wrap().w_full()));
    } else if state.settings.presets.is_empty() {
        list = list.child(text("No presets saved for this game yet. Save the current look below or import a share code.").font(SMALL).color(dim()).wrap().w_full());
    } else {
        let mut rows = col().w_full().radius(5.0).border(1.0, line());
        for (index, preset) in state.settings.presets.iter().enumerate() {
            let name = preset.name.clone();
            let code = preset.code.clone();
            let delete_name = preset.name.clone();
            let use_name = preset.name.clone();
            let pending_here = state.settings.presets_busy.as_deref() == Some(preset.name.as_str());
            let mut preset_row = row().w_full().px(10.0).py(6.0).gap(8.0).items_center()
                .child(
                    text(preset.name.clone())
                        .font(SMALL.mono())
                        .color(muted())
                        .grow(1.0)
                        .shrink()
                        .truncate()
                        .help(preset.name.clone()),
                )
                .child(
                    widgets::button_with_icon(format!("preset-use-{index}"), "Use", ButtonKind::Secondary, true, busy || state.settings.dirty() || state.settings.saving, Some(icons::glyph(icons::CHECK, 11.0, ink())))
                        .on_press(move |s: &mut UiState, _tx: &mut Tx| settings_state::use_preset(s, use_name.clone())),
                )
                .child(
                    widgets::button_with_icon(format!("preset-copy-{index}"), "Copy code", ButtonKind::Ghost, true, busy, Some(icons::glyph(icons::COPY, 11.0, muted())))
                        .on_press(move |_s: &mut UiState, tx: &mut Tx| {
                            tx.copy(code.clone());
                        }),
                );
            let name_for_delete = delete_name.clone();
            preset_row = preset_row.child(
                widgets::button_with_icon(format!("preset-delete-{index}"), "Delete", ButtonKind::Danger, true, busy || pending_here, Some(icons::glyph(icons::TRASH, 11.0, danger())))
                    .on_press(move |s: &mut UiState, _tx: &mut Tx| settings_state::delete_preset(s, name_for_delete.clone())),
            );
            rows = rows.child(preset_row);
            if index + 1 < state.settings.presets.len() {
                rows = rows.child(hairline(line()).w_full());
            }
            let _ = name;
        }
        list = list.child(rows);
    }
    let mut name_row = row().w_full().gap(8.0).items_end();
    let name_field = field(
        "New preset",
        None,
        text_input(&state.settings.preset_name, BODY)
            .key("dlss5-new-preset")
            .label("New preset")
            .align_y(Align::Center)
            .placeholder("Name for the current look", dim())
            .w_full()
            .h(32.0)
            .px(8.0)
            .radius(5.0)
            .fill(elevated())
            .border(1.0, line())
            .color(ink())
            .on_edit(|s: &mut UiState| &mut s.settings.preset_name),
    );
    name_row = name_row.child(name_field.grow(1.0).shrink().min_w(0.0));
    name_row = name_row.child(
        widgets::button_with_icon("dlss5-preset-save", "Save", ButtonKind::Secondary, false, busy || state.settings.preset_name.text.trim().is_empty(), Some(icons::glyph(icons::SAVE, 12.0, ink())))
            .on_press(|s: &mut UiState, _tx: &mut Tx| settings_state::save_preset(s)),
    );
    let import_input = text_input(&state.settings.preset_import, SMALL.mono())
        .key("dlss5-import")
        .label("Import a share code")
        .placeholder("Paste the code here", dim())
        .w_full()
        .px(8.0)
        .py(6.0)
        .radius(5.0)
        .fill(elevated())
        .border(1.0, line())
        .color(ink())
        .wrap()
        .h(78.0)
        .on_edit(|s: &mut UiState| &mut s.settings.preset_import);
    let import_field = field(
        "Import a share code",
        Some("Paste a share code, or a chat message with one in it."),
        col().w_full().gap(8.0).child(import_input).child(
            row().w_full().justify_end().child(
                widgets::button_with_icon("dlss5-import-button", "Import", ButtonKind::Secondary, false, busy || state.settings.preset_import.text.trim().is_empty(), Some(icons::glyph(icons::IMPORT, 12.0, ink())))
                    .on_press(|s: &mut UiState, _tx: &mut Tx| settings_state::import_preset(s)),
            ),
        ),
    );
    let from_mods = row().w_full().gap(10.0).items_center()
        .child(
            text("Read presets saved by RenoDX DLSS, RenoDX DLSS5 or OptiScaler NR in ReShade.ini and OptiScaler.ini beside the game executable.")
                .font(SMALL_11)
                .color(dim())
                .wrap()
                .grow(1.0)
                .shrink()
                .min_w(0.0),
        )
        .child(
            widgets::button_with_icon("dlss5-from-mods", "From mods", ButtonKind::Secondary, true, busy, Some(icons::glyph(icons::IMPORT, 12.0, ink())))
                .on_press(|s: &mut UiState, _tx: &mut Tx| settings_state::import_mod_presets(s)),
        );
    let content = col().w_full().gap(12.0)
        .child(list)
        .child(name_row)
        .child(import_field)
        .child(from_mods);
    let aside = Some(
        widgets::button_with_icon("dlss5-export", "Export current look", ButtonKind::Ghost, true, busy, Some(icons::glyph(icons::SHARE2, 11.0, ink())))
            .on_press(|s: &mut UiState, _tx: &mut Tx| settings_state::export_look(s)),
    );
    widgets::section("DLSS 5 presets", aside, content)
}
