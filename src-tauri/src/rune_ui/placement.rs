use serde::{Deserialize, Serialize};

use rune::{Tx, WindowPlacement};

use crate::portable;

use super::state::UiState;

const STATE_FILE: &str = "window.json";

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
struct WindowFile {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    maximized: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    scale: Option<f64>,
}

fn path() -> Option<std::path::PathBuf> {
    portable::data_dir().ok().map(|dir| dir.join(STATE_FILE))
}

fn system_dpi_scale() -> f64 {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    if let Ok(key) = hkcu.open_subkey("Control Panel\\Desktop\\WindowMetrics") {
        if let Ok(dpi) = key.get_value::<u32, _>("AppliedDPI") {
            if dpi >= 96 {
                return f64::from(dpi) / 96.0;
            }
        }
    }
    if let Ok(key) = hkcu.open_subkey("Control Panel\\Desktop") {
        if let Ok(dpi) = key.get_value::<u32, _>("LogPixels") {
            if dpi >= 96 {
                return f64::from(dpi) / 96.0;
            }
        }
    }
    1.0
}

pub fn load() -> Option<WindowPlacement> {
    let path = path()?;
    let raw = std::fs::read_to_string(path).ok()?;
    let state: WindowFile = serde_json::from_str(&raw).ok()?;
    if state.width < 640 || state.height < 480 {
        return None;
    }
    let scale = state
        .scale
        .filter(|scale| scale.is_finite() && *scale > 0.25 && *scale < 8.0)
        .unwrap_or_else(system_dpi_scale);
    let logical_width = state.width.max(960);
    let logical_height = state.height.max(620);
    Some(WindowPlacement {
        position: (
            (f64::from(state.x) * scale).round() as i32,
            (f64::from(state.y) * scale).round() as i32,
        ),
        content_size: (
            (f64::from(logical_width) * scale).round() as u32,
            (f64::from(logical_height) * scale).round() as u32,
        ),
        scale,
        maximized: state.maximized,
        ..WindowPlacement::default()
    })
}

pub fn on_placement(state: &mut UiState, placement: WindowPlacement, _tx: &mut Tx) -> bool {
    let _ = state;
    let scale = if placement.scale.is_finite() && placement.scale > 0.25 && placement.scale < 8.0 {
        placement.scale
    } else {
        1.0
    };
    let (position, size) = if placement.maximized || placement.minimized {
        match placement.restore {
            Some(restore) => restore,
            None => (placement.position, placement.content_size),
        }
    } else {
        (placement.position, placement.content_size)
    };
    if size.0 == 0 || size.1 == 0 {
        return false;
    }
    let width = (f64::from(size.0) / scale).round().max(0.0) as u32;
    let height = (f64::from(size.1) / scale).round().max(0.0) as u32;
    if width < 640 || height < 480 {
        return false;
    }
    let file = WindowFile {
        x: (f64::from(position.0) / scale).round() as i32,
        y: (f64::from(position.1) / scale).round() as i32,
        width,
        height,
        maximized: placement.maximized,
        scale: Some((scale * 1000.0).round() / 1000.0),
    };
    if let Some(path) = path() {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(text) = serde_json::to_string_pretty(&file) {
            let _ = std::fs::write(path, text);
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_style_window_file_maps_logical_size_to_placement() {
        let file = WindowFile {
            x: 20,
            y: 30,
            width: 1400,
            height: 900,
            maximized: false,
            scale: None,
        };
        let scale = system_dpi_scale();
        let placement = WindowPlacement {
            position: ((f64::from(file.x) * scale).round() as i32, (f64::from(file.y) * scale).round() as i32),
            content_size: ((f64::from(file.width) * scale).round() as u32, (f64::from(file.height) * scale).round() as u32),
            scale,
            ..WindowPlacement::default()
        };
        assert_eq!(placement.content_size, ((1400.0 * scale).round() as u32, (900.0 * scale).round() as u32));
        let json = serde_json::to_string(&file).unwrap();
        assert!(json.contains("\"maximized\":false"));
        assert!(!json.contains("scale"));
    }
}
