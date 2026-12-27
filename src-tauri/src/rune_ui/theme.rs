use rune::tok::TextStyle;
use rune::{Color, hex};

pub(super) fn c(value: &str) -> Color {
    hex(value).unwrap_or(Color::TRANSPARENT)
}

pub(super) fn bg() -> Color { c("#101318") }
pub(super) fn chrome() -> Color { c("#0e1116") }
pub(super) fn dock() -> Color { c("#12151b") }
pub(super) fn raised() -> Color { c("#181d25") }
pub(super) fn elevated() -> Color { c("#1c2028") }
pub(super) fn hover() -> Color { c("#252b34") }
pub(super) fn line() -> Color { c("#272d36") }
pub(super) fn line_strong() -> Color { c("#343b46") }
pub(super) fn ink() -> Color { c("#f3f6fa") }
pub(super) fn soft() -> Color { c("#d3d9e2") }
pub(super) fn muted() -> Color { c("#9da7b7") }
pub(super) fn dim() -> Color { c("#8d98a9") }
pub(super) fn accent() -> Color { c("#ff8c56") }
pub(super) fn accent_ink() -> Color { c("#13161c") }
pub(super) fn accent_hover() -> Color { c("#ffac7e") }
pub(super) fn success() -> Color { c("#78e7bb") }
pub(super) fn second() -> Color { c("#80d2ff") }
pub(super) fn warn() -> Color { c("#ffbe72") }
pub(super) fn danger() -> Color { c("#f07171") }

pub(super) const MICRO: TextStyle = TextStyle::new(10.5, 400.0);
pub(super) const SMALL_11: TextStyle = TextStyle::new(11.0, 400.0);
pub(super) const BODY_12: TextStyle = TextStyle::new(12.0, 450.0);
pub(super) const BUTTON_SMALL: TextStyle = TextStyle::new(12.0, 500.0);
pub(super) const SMALL: TextStyle = TextStyle::new(11.5, 400.0);
pub(super) const SMALL_MED: TextStyle = TextStyle::new(11.5, 500.0);
pub(super) const BODY: TextStyle = TextStyle::new(12.5, 450.0);
pub(super) const BODY_MED: TextStyle = TextStyle::new(12.5, 500.0);
pub(super) const TITLE: TextStyle = TextStyle::new(17.0, 600.0);
pub(super) const TOP_TITLE: TextStyle = TextStyle::new(18.0, 660.0);
pub(super) const MONO: TextStyle = TextStyle::new(11.0, 400.0);
pub(super) const MONO_10: TextStyle = TextStyle::new(10.0, 400.0);
pub(super) const MONO_SMALL: TextStyle = TextStyle::new(10.5, 400.0);
