use rune::tok::TextStyle;
use rune::{Color, hex};

pub fn c(value: &str) -> Color {
    hex(value).expect("valid theme colour")
}

pub fn bg() -> Color { c("#0b0b0c") }
pub fn raised() -> Color { c("#111113") }
pub fn elevated() -> Color { c("#17171a") }
pub fn hover() -> Color { c("#1e1e22") }
pub fn line() -> Color { c("#26262b") }
pub fn line_strong() -> Color { c("#35353c") }
pub fn ink() -> Color { c("#f2f2f3") }
pub fn muted() -> Color { c("#a3a3ab") }
pub fn dim() -> Color { c("#6d6d76") }
pub fn accent() -> Color { c("#4ade80") }
pub fn accent_ink() -> Color { c("#06280f") }
pub fn accent_hover() -> Color { c("#5be58c") }
pub fn warn() -> Color { c("#f5a524") }
pub fn danger() -> Color { c("#f07171") }

pub const TINY: TextStyle = TextStyle::new(10.0, 500.0);
pub const MICRO: TextStyle = TextStyle::new(10.5, 400.0);
pub const SMALL_11: TextStyle = TextStyle::new(11.0, 400.0);
pub const LABEL: TextStyle = TextStyle::new(11.0, 400.0);
pub const BODY_12: TextStyle = TextStyle::new(12.0, 400.0);
pub const BUTTON_SMALL: TextStyle = TextStyle::new(12.0, 500.0);
pub const SMALL: TextStyle = TextStyle::new(11.5, 400.0);
pub const SMALL_MED: TextStyle = TextStyle::new(11.5, 500.0);
pub const BODY: TextStyle = TextStyle::new(12.5, 400.0);
pub const BODY_MED: TextStyle = TextStyle::new(12.5, 500.0);
pub const TITLE: TextStyle = TextStyle::new(17.0, 600.0);
pub const TOP_TITLE: TextStyle = TextStyle::new(12.5, 600.0);
pub const SECTION: TextStyle = TextStyle::new(11.0, 400.0);
pub const MONO: TextStyle = TextStyle::new(11.0, 400.0);
pub const MONO_10: TextStyle = TextStyle::new(10.0, 400.0);
pub const MONO_SMALL: TextStyle = TextStyle::new(10.5, 400.0);
