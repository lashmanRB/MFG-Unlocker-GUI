use rune::{Color, El, col, el, hairline, row, text};

use super::icons;
use super::theme::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ButtonKind {
    Primary,
    Secondary,
    Ghost,
    Danger,
}

pub fn button(
    key: impl Into<String>,
    label: impl Into<String>,
    kind: ButtonKind,
    small: bool,
    disabled: bool,
) -> El {
    button_with_icon(key, label, kind, small, disabled, None)
}

pub fn button_with_icon(
    key: impl Into<String>,
    label: impl Into<String>,
    kind: ButtonKind,
    small: bool,
    disabled: bool,
    icon: Option<El>,
) -> El {
    let key = key.into();
    let label = label.into();
    let (fill, border, ink_color) = match kind {
        ButtonKind::Primary => (accent(), Color::TRANSPARENT, accent_ink()),
        ButtonKind::Secondary => (raised(), line(), ink()),
        ButtonKind::Ghost => (Color::TRANSPARENT, Color::TRANSPARENT, muted()),
        ButtonKind::Danger => (raised(), line(), danger()),
    };
    let hover = match kind {
        ButtonKind::Primary => accent_hover(),
        ButtonKind::Danger => danger().alpha(0.10),
        _ => hover(),
    };
    let fg = ink_color;
    let mut content = row()
        .gap(if small { 6.0 } else { 8.0 })
        .items_center()
        .justify_center();
    if let Some(icon) = icon {
        content = content.child(icon);
    }
    content = content.child(
        text(label.clone())
            .font(if small { BUTTON_SMALL } else { BODY_MED })
            .color(fg),
    );
    let mut button = el()
        .key(key)
        .role("button")
        .label(label)
        .focusable(!disabled)
        .press_on_return()
        .h(if small { 28.0 } else { 32.0 })
        .px(if small { 8.0 } else { 10.0 })
        .center()
        .radius(6.0)
        .fill(fill)
        .border(1.0, border)
        .hover_fill(hover)
        .disabled(disabled)
        .child(content);
    if disabled {
        button = button.opacity(0.45);
    }
    button
}

pub fn section(title: &str, aside: Option<El>, body: El) -> El {
    let mut header = row()
        .w_full()
        .h(32.0)
        .items_center()
        .justify_between()
        .gap(12.0)
        .px(12.0)
        .child(text(title.to_uppercase()).font(SECTION.tracking(0.44)).color(muted()));
    if let Some(aside) = aside {
        header = header.child(aside);
    }
    col()
        .w_full()
        .radius(6.0)
        .fill(raised())
        .border(1.0, line())
        .child(header)
        .child(hairline(line()).w_full())
        .child(el().w_full().padding(12.0).child(body))
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Warn,
    Danger,
    Info,
}

pub fn callout(tone: Tone, content: El) -> El {
    let (stroke, fill, fg, path) = match tone {
        Tone::Warn => (warn().alpha(0.25), warn().alpha(0.06), warn(), icons::TRIANGLEALERT),
        Tone::Danger => (danger().alpha(0.30), danger().alpha(0.06), danger(), icons::TRIANGLEALERT),
        Tone::Info => (line(), elevated(), muted(), icons::INFO),
    };
    row()
        .w_full()
        .items_start()
        .gap(8.0)
        .px(10.0)
        .py(6.0)
        .radius(5.0)
        .fill(fill)
        .border(1.0, stroke)
        .child(el().pt(1.0).child(icons::glyph(path, 13.0, fg)))
        .child(el().grow(1.0).shrink().child(content))
}

pub fn state_chip(state: &str) -> El {
    let (label, text_color, fill) = match state {
        "supported" => ("HOOKS FOUND", accent(), accent().alpha(0.10)),
        "likely" => ("LIKELY", warn(), warn().alpha(0.10)),
        "scene-feed" => ("SCENE FEED", accent(), accent().alpha(0.10)),
        "scene-candidate" => ("CHECK RENDERER", warn(), warn().alpha(0.10)),
        "vulkan-only" => ("CHECK VULKAN SETUP", warn(), warn().alpha(0.10)),
        "unsupported-32" => ("32-BIT", danger().alpha(0.80), danger().alpha(0.10)),
        "unsupported-dx9" => ("DX9/10 ONLY", danger().alpha(0.80), danger().alpha(0.10)),
        "no-frame-gen" => ("NO FG HOOKS", danger().alpha(0.80), danger().alpha(0.10)),
        _ => ("UNKNOWN", muted(), hover()),
    };
    row()
        .gap(4.0)
        .px(6.0)
        .py(1.0)
        .radius(3.0)
        .fill(fill)
        .items_center()
        .child(el().size(4.0, 4.0).radius(2.0).fill(text_color))
        .child(text(label).font(TINY.tracking(0.60)).color(text_color))
        .help(match state {
            "supported" => "Frame generation and Streamline files found beside the executable. Whether the game offers Frame Generation in its own menu is a separate question.",
            "likely" => "Frame generation files without a Streamline interposer, or NVIDIA lists this title so the files may come from the NVIDIA app.",
            "scene-feed" => "MFG Unlocker 1.8.1 can use its scene feed to add frame generation where the game has no suitable DLSS integration, in 64-bit DirectX 11, DirectX 12 and Vulkan games.",
            "scene-candidate" => "A 64-bit game whose renderer could not be confirmed. The scene feed supports 64-bit DirectX 11, DirectX 12 and Vulkan games, but not 32-bit or DirectX 9 games.",
            "vulkan-only" => "Vulkan support is available through the scene feed in MFG Unlocker 1.8.1. Vulkan games may need winmm.dll or dinput8.dll as the proxy name.",
            "unsupported-32" => "The scene feed requires a 64-bit game.",
            "unsupported-dx9" => "The scene feed requires 64-bit DirectX 11, DirectX 12 or Vulkan.",
            "no-frame-gen" => "DLSS Super Resolution or Streamline files found, but no frame generation files.",
            _ => "No DLSS files found beside the executable. The game may still receive Frame Generation through an NVIDIA app override.",
        })
}

pub fn vline() -> El {
    el().w(1.0).h(12.0).fill(line())
}
