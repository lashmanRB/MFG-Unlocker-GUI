use serde::{Deserialize, Serialize};

use crate::portable;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UiPrefs {
    #[serde(default = "default_zoom")]
    pub zoom: f32,
}

impl Default for UiPrefs {
    fn default() -> Self {
        Self { zoom: 1.0 }
    }
}

fn default_zoom() -> f32 {
    1.0
}

impl UiPrefs {
    pub fn load() -> Self {
        let Ok(dir) = portable::data_dir() else {
            return Self::default();
        };
        let Ok(text) = std::fs::read_to_string(dir.join("ui.json")) else {
            if let Some(zoom) = legacy_zoom(&dir) {
                let prefs = Self { zoom };
                prefs.save();
                return prefs;
            }
            return Self::default();
        };
        let mut prefs: Self = serde_json::from_str(&text).unwrap_or_default();
        if !prefs.zoom.is_finite() {
            prefs.zoom = 1.0;
        }
        prefs.zoom = prefs.zoom.clamp(0.75, 1.75);
        prefs
    }

    pub fn save(&self) {
        let Ok(dir) = portable::data_dir() else {
            return;
        };
        let Ok(text) = serde_json::to_string_pretty(self) else {
            return;
        };
        let _ = std::fs::write(dir.join("ui.json"), text);
    }

    pub fn save_async(zoom: f32) {
        let prefs = UiPrefs { zoom };
        let _ = rune::task::spawn("save ui preferences", move || prefs.save());
    }
}

// The Tauri build kept this in the WebView profile's local storage. Reading the
// plain-text LevelDB log is only a first-start fallback; ui.json takes over after.
fn legacy_zoom(data_dir: &std::path::Path) -> Option<f32> {
    let dir = data_dir
        .join("webview")
        .join("EBWebView")
        .join("Default")
        .join("Local Storage")
        .join("leveldb");
    let entries = std::fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if !matches!(path.extension().and_then(|value| value.to_str()), Some("log" | "ldb")) {
            continue;
        }
        let Ok(bytes) = std::fs::read(&path) else { continue };
        if let Some(zoom) = zoom_from_local_storage(&bytes) {
            return Some(zoom);
        }
    }
    None
}

fn zoom_from_local_storage(bytes: &[u8]) -> Option<f32> {
    const KEY: &[u8] = b"mfg.uiZoom";
    let at = bytes.windows(KEY.len()).position(|window| window == KEY)?;
    let tail = &bytes[at + KEY.len()..];
    let start = tail.iter().position(|byte| byte.is_ascii_digit())?;
    let end = tail[start..]
        .iter()
        .position(|byte| !(byte.is_ascii_digit() || *byte == b'.'))
        .map(|length| start + length)
        .unwrap_or(tail.len());
    let zoom = std::str::from_utf8(&tail[start..end])
        .ok()?
        .trim_end_matches('.')
        .parse::<f32>()
        .ok()?;
    (zoom.is_finite() && (0.75..=1.75).contains(&zoom)).then_some(zoom)
}

#[cfg(test)]
mod tests {
    use super::zoom_from_local_storage;

    #[test]
    fn reads_the_old_webview_zoom_value() {
        let mut raw = b"junk#_http://tauri.localhost..mfg.uiZoom".to_vec();
        raw.extend_from_slice(&[0, 0, b'1', b'.', b'3', b'.', b'!', b'M']);
        assert_eq!(zoom_from_local_storage(&raw), Some(1.3));
        assert_eq!(zoom_from_local_storage(b"mfg.uiZoom garbage"), None);
    }
}
