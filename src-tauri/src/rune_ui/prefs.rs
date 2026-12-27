use serde::{Deserialize, Serialize};

use crate::portable;
use super::state::{Panel,Sort,ToastTone,UiState};
use rune::{TextEdit,Tx};

#[derive(Clone,Copy,Debug,Default,PartialEq,Eq,Serialize,Deserialize)]
pub(super) enum Grain { Off, #[default] Fine, Medium, Strong }

#[derive(Clone,Copy,Debug,Default,PartialEq,Eq,Serialize,Deserialize)]
pub(super) enum DragSpeed { Precise, #[default] Standard, Fast }

impl DragSpeed {
    pub(super) fn factor(self) -> f32 {
        match self {Self::Precise=>2.0, Self::Standard=>1.0, Self::Fast=>0.5}
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiPrefs {
    pub automatic:bool,
    pub pinned:std::collections::BTreeSet<String>,
    pub zoom: f32,
    pub grain:Grain,
    pub order:Sort,
    pub still:bool,
    pub hints:bool,
    pub drag:DragSpeed,
}

impl Default for UiPrefs {
    fn default() -> Self {
        Self { automatic:true,pinned:Default::default(),zoom:1.0,grain:Grain::Fine,order:Sort::Ascending,still:false,hints:true,drag:DragSpeed::Standard }
    }
}

#[derive(Default)]
pub(super) struct Preview {
    pub before:UiPrefs,
    pub controls:bool,
    pub zoom:TextEdit,
    pub practice:TextEdit,
}

pub(super) fn number(edit:&TextEdit,min:i32,max:i32) -> Option<i32> {
    edit.text.trim().parse::<i32>().ok().filter(|n|(min..=max).contains(n))
}

pub(super) fn open(s:&mut UiState) {
    s.prefs.order=s.order;
    s.prefs.zoom=s.zoom;
    s.preview.before=s.prefs.clone();
    s.preview.controls=false;
    s.preview.zoom.replace_text(format!("{:.0}",s.zoom*100.0));
    s.preview.practice.replace_text("120");
    s.panel=Some(Panel::Preferences);
}

pub(super) fn reset(s:&mut UiState) {
    s.prefs=UiPrefs{automatic:s.prefs.automatic,pinned:s.prefs.pinned.clone(),..UiPrefs::default()};
    s.zoom=1.0;
    s.preview.zoom.replace_text("100");
    s.preview.practice.replace_text("120");
}

pub(super) fn cancel(s:&mut UiState,_:&mut Tx) {
    s.prefs=s.preview.before.clone();
    s.zoom=s.prefs.zoom;
    s.panel=None;
}

pub(super) fn preview(s:&mut UiState) -> bool {
    if s.panel!=Some(Panel::Preferences) {return false;}
    let Some(percent)=number(&s.preview.zoom,75,175) else {return false};
    let zoom=percent as f32/100.0;
    if (zoom-s.zoom).abs()<0.0001 {return false;}
    s.zoom=zoom;
    s.prefs.zoom=zoom;
    true
}

pub(super) fn apply(s:&mut UiState,tx:&mut Tx) {
    if number(&s.preview.zoom,75,175).is_none() {return;}
    preview(s);
    s.panel=None;
    s.order=s.prefs.order;
    s.persist_preferences();
    s.push_toast(tx,ToastTone::Ok,"App preferences applied");
}

impl UiPrefs {
    pub fn load() -> Self {
        let Ok(dir) = portable::data_dir() else {
            return Self::default();
        };
        let Ok(text) = std::fs::read_to_string(dir.join("ui.json")) else {
            if let Some(zoom) = legacy_zoom(&dir) {
                let prefs = Self { zoom,..Self::default() };
                let _=prefs.save_to(&dir);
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

    fn save_to(&self,dir:&std::path::Path) -> Result<(),String> {
        use std::io::Write;
        let text=serde_json::to_vec_pretty(self).map_err(|e|e.to_string())?;
        let temp=dir.join(format!("ui-{}.tmp",std::process::id()));
        let mut file=std::fs::File::create_new(&temp).map_err(|e|e.to_string())?;
        let saved=file.write_all(&text).and_then(|()|file.sync_all());
        drop(file);
        saved.and_then(|()|std::fs::rename(&temp,dir.join("ui.json"))).map_err(|e|{
            let _=std::fs::remove_file(&temp);
            e.to_string()
        })
    }

    pub fn save_async(self,handle:rune::AppHandle<UiState>) {
        use std::sync::{Mutex,atomic::{AtomicU64,Ordering}};
        static LATEST:AtomicU64=AtomicU64::new(0);
        static WRITER:Mutex<()>=Mutex::new(());
        let ticket=LATEST.fetch_add(1,Ordering::Relaxed)+1;
        let report=handle.clone();
        let task=rune::task::spawn("save ui preferences", move || {
            let _guard=WRITER.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            if LATEST.load(Ordering::Relaxed)!=ticket {return;}
            if let Err(error)=portable::data_dir().and_then(|dir|self.save_to(&dir)) {
                report.update(move |s,tx|s.push_toast(tx,ToastTone::Error,format!("Could not save preferences: {error}")));
            }
        });
        if let Err(error)=task {handle.update(move |s,tx|s.push_toast(tx,ToastTone::Error,error.to_string()));}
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
    fn zoom_only_preferences_upgrade_and_all_options_round_trip() {
        use super::{UiPrefs,Grain,DragSpeed,Sort};
        let old:UiPrefs=serde_json::from_str(r#"{"zoom":1.25}"#).unwrap();
        assert_eq!(old,UiPrefs{zoom:1.25,..UiPrefs::default()});
        let prefs=UiPrefs{automatic:false,pinned:["game:test".into()].into(),zoom:1.35,grain:Grain::Strong,drag:DragSpeed::Fast,hints:false,still:true,order:Sort::Native};
        assert_eq!(serde_json::from_str::<UiPrefs>(&serde_json::to_string(&prefs).unwrap()).unwrap(),prefs);
    }

    #[test]
    fn preferences_replace_an_existing_portable_file() -> Result<(),String> {
        let dir=std::env::temp_dir().join(format!("mfg-ui-prefs-{}",std::process::id()));
        std::fs::create_dir(&dir).map_err(|e|e.to_string())?;
        let mut prefs=super::UiPrefs::default();
        prefs.save_to(&dir)?;
        prefs.zoom=1.35;
        prefs.hints=false;
        prefs.save_to(&dir)?;
        let file=dir.join("ui.json");
        let bytes=std::fs::read(&file).map_err(|e|e.to_string())?;
        let restored:super::UiPrefs=serde_json::from_slice(&bytes).map_err(|e|e.to_string())?;
        assert_eq!(restored,prefs);
        std::fs::remove_file(file).map_err(|e|e.to_string())?;
        std::fs::remove_dir(dir).map_err(|e|e.to_string())
    }

    #[test]
    fn reads_the_old_webview_zoom_value() {
        let mut raw = b"junk#_http://tauri.localhost..mfg.uiZoom".to_vec();
        raw.extend_from_slice(&[0, 0, b'1', b'.', b'3', b'.', b'!', b'M']);
        assert_eq!(zoom_from_local_storage(&raw), Some(1.3));
        assert_eq!(zoom_from_local_storage(b"mfg.uiZoom garbage"), None);
    }
}
