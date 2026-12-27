use rune::{Color, El, el, row, text};

use super::icons;
use super::theme::*;

pub(super) fn inline(key:impl Into<String>,label:impl Into<String>) -> El {
    row().key(key.into()).label(label.into()).role("button").focusable(true).press_on_return()
        .items_center().gap(7.0).hover_group_pointer()
}

pub(super) fn tab(key:impl Into<String>,label:&str,icon:Option<&str>,active:bool) -> El {
    let color=if active {ink()} else {muted()};
    let mut button=inline(key,label).role("tab").focus_selected(active).h_full();
    if let Some(path)=icon {button=button.child(icons::glyph(path,16.0,color).group_color(ink()));}
    button.child(text(label).font(rune::tok::TextStyle::new(13.5,535.0)).color(color).group_color(ink()))
        .child(el().pin(Some(0.0),None,Some(0.0),Some(0.0)).h(2.0).fill(accent())
            .opacity(if active {1.0} else {0.0}).opacity_motion(super::motion::HOVER))
}

pub(super) fn minor(key:&str,label:&str,path:&str,color:Color)->El {
    let over=if color==danger() {c("#ff9b9f")} else {ink()};
    inline(key,label).h(38.0).child(icons::glyph(path,16.0,color).group_color(over))
        .child(text(label).font(rune::tok::TextStyle::new(13.0,500.0)).color(color).group_color(over))
}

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
    let inactive = disabled && kind == ButtonKind::Primary;
    let (fill, border, ink_color) = match kind {
        ButtonKind::Primary if inactive => (c("#313844"), c("#454e5c"), c("#c1cbd9")),
        ButtonKind::Primary => (accent(), Color::TRANSPARENT, accent_ink()),
        ButtonKind::Secondary => (c("#212733"), c("#404855"), ink()),
        ButtonKind::Ghost => (Color::TRANSPARENT, Color::TRANSPARENT, soft()),
        ButtonKind::Danger => (raised(), line(), danger()),
    };
    let hover = match kind {
        ButtonKind::Primary => accent_hover(),
        ButtonKind::Danger => danger().alpha(0.10),
        ButtonKind::Secondary => c("#343d4a"),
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
            .font(if small { BUTTON_SMALL } else {
                rune::tok::TextStyle::new(13.0, if kind==ButtonKind::Primary {630.0} else {550.0}).tracking(-0.2)
            })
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
        .radius(if small { 6.0 } else { 8.0 })
        .fill(fill)
        .border(1.0, border)
        .hover_fill(hover)
        .disabled(disabled)
        .child(content);
    if disabled && !inactive {
        button = button.opacity(0.45);
    }
    button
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

pub fn vline() -> El {
    el().w(1.0).h(12.0).fill(line())
}
