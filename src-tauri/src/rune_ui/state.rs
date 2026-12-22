use std::cmp::Ordering;
use std::collections::{HashMap, VecDeque};
use std::time::{Duration, SystemTime};

use rune::{AppHandle, Image, ImageCache, Mods, TextEdit, Tx};

use crate::app_core;
use crate::appupdate::AppUpdate;
use crate::model::{
    AutoUpdateReport, GameEntry, ProxyOption, ReleaseInfo, ScanProgress, ScanResult, UpdatedGame,
};

use super::prefs;
use super::diagnostics_state::{self, DiagnosticsUi};
use super::bulk_state::BulkUi;
use super::wizard_state::WizardUi;
use super::wizard_state;
use super::settings_state::{self, SettingsUi};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoadPhase {
    Loading,
    Ready,
    Error(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RailFilter {
    All,
    Supported,
    Installed,
    SceneFeed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkspaceTab {
    Overview,
    Settings,
    Diagnostics,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstallBusy {
    Install,
    Undo,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstallDialogMode {
    None,
    Replace,
    Undo,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PendingIntent {
    Select(String),
    Add,
    Rescan,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastTone {
    Ok,
    Info,
    Warn,
    Error,
}

#[derive(Clone, Debug)]
pub struct Toast {
    pub id: u64,
    pub tone: ToastTone,
    pub message: String,
    pub expires: SystemTime,
}

pub struct CoverSlot {
    pub image: Option<Image>,
    pub loading: bool,
    pub failed: bool,
}

pub struct UiState {
    pub handle: Option<AppHandle<UiState>>,
    pub phase: LoadPhase,
    pub scan: Option<ScanResult>,
    pub games: Vec<GameEntry>,
    pub selected_id: Option<String>,
    pub selected_ids: Vec<String>,
    pub search: TextEdit,
    pub filter: RailFilter,
    pub scanning: bool,
    pub adding: bool,
    pub refreshing: bool,
    pub updating_all: bool,
    pub auto_update_busy: bool,
    pub release: Option<ReleaseInfo>,
    pub release_failed: bool,
    pub app_update: Option<AppUpdate>,
    pub app_update_installing: bool,
    pub app_update_error: Option<String>,
    pub auto_update_started: bool,
    pub app_check_busy: bool,
    pub scan_ticket: u64,
    pub scan_progress: Option<ScanProgress>,
    pub auto_update_ticket: u64,
    pub app_check_ticket: u64,
    pub rescan_ticket: u64,
    pub tab: WorkspaceTab,
    pub zoom: f32,
    pub selected_exe: Option<String>,
    pub proxy_options: Vec<ProxyOption>,
    pub proxy_loading: bool,
    pub proxy_error: Option<String>,
    pub proxy_ticket: u64,
    pub dll_name: String,
    pub install_busy: Option<InstallBusy>,
    pub install_error: Option<String>,
    pub install_streamline: bool,
    pub install_dialog: InstallDialogMode,
    pub proxy_menu_open: bool,
    pub launching: bool,
    pub opening: bool,
    pub applying_exe: bool,
    pub toasts: Vec<Toast>,
    pub toast_seq: u64,
    pub toast_wake: Option<SystemTime>,
    pub cover_cache: Option<ImageCache>,
    pub covers: HashMap<String, CoverSlot>,
    pub cover_lru: VecDeque<String>,
    pub fixture_mode: bool,
    pub settings: SettingsUi,
    pub diag: DiagnosticsUi,
    pub bulk: Option<BulkUi>,
    pub bulk_ticket: u64,
    pub pending_intent: Option<PendingIntent>,
    pub wizard: Option<WizardUi>,
    pub wizard_ticket: u64,
}

impl UiState {
    pub fn new(handle: Option<AppHandle<UiState>>) -> Self {
        let prefs = prefs::UiPrefs::load();
        Self {
            handle,
            phase: LoadPhase::Loading,
            scan: None,
            games: Vec::new(),
            selected_id: None,
            selected_ids: Vec::new(),
            search: TextEdit::default(),
            filter: RailFilter::All,
            scanning: false,
            adding: false,
            refreshing: false,
            updating_all: false,
            auto_update_busy: false,
            release: None,
            release_failed: false,
            app_update: None,
            app_update_installing: false,
            app_update_error: None,
            auto_update_started: false,
            app_check_busy: false,
            scan_ticket: 0,
            scan_progress: None,
            auto_update_ticket: 0,
            app_check_ticket: 0,
            rescan_ticket: 0,
            tab: WorkspaceTab::Overview,
            zoom: prefs.zoom.clamp(0.75, 1.75),
            selected_exe: None,
            proxy_options: Vec::new(),
            proxy_loading: false,
            proxy_error: None,
            proxy_ticket: 0,
            dll_name: String::new(),
            install_busy: None,
            install_error: None,
            install_streamline: false,
            install_dialog: InstallDialogMode::None,
            proxy_menu_open: false,
            launching: false,
            opening: false,
            applying_exe: false,
            toasts: Vec::new(),
            toast_seq: 0,
            toast_wake: None,
            cover_cache: None,
            covers: HashMap::new(),
            cover_lru: VecDeque::new(),
            fixture_mode: false,
            settings: SettingsUi::default(),
            diag: DiagnosticsUi::default(),
            bulk: None,
            bulk_ticket: 0,
            pending_intent: None,
            wizard: None,
            wizard_ticket: 0,
        }
    }

    pub fn selected_game(&self) -> Option<&GameEntry> {
        let id = self.selected_id.as_deref()?;
        self.games.iter().find(|game| game.id == id)
    }

    pub fn scene_runtime_recommended(&self, game: &GameEntry) -> bool {
        let rtx = self.scan.as_ref().is_some_and(|scan| scan.gpu.max_multiplier > 0);
        rtx && !game.compat.has_frame_gen
            && !game.compat.has_streamline
            && !game.compat.has_streamline_folder
            && matches!(game.compat.state.as_str(), "scene-feed" | "scene-candidate")
    }

    pub fn default_scene_runtime(&mut self) {
        self.install_streamline = self
            .selected_game()
            .is_some_and(|game| self.scene_runtime_recommended(game));
    }

    pub fn visible_games(&self) -> Vec<&GameEntry> {
        let needle = self.search.text.trim().to_lowercase();
        let mut visible: Vec<&GameEntry> = self
            .games
            .iter()
            .filter(|game| match self.filter {
                RailFilter::All => true,
                RailFilter::Supported => compatible(&game.compat.state),
                RailFilter::Installed => game.install.is_some(),
                RailFilter::SceneFeed => matches!(game.compat.state.as_str(), "scene-feed" | "scene-candidate"),
            })
            .filter(|game| {
                if needle.is_empty() {
                    return true;
                }
                game.name.to_lowercase().contains(&needle)
                    || game.install_dir.to_lowercase().contains(&needle)
                    || game
                        .app_id
                        .is_some_and(|id| id.to_string().contains(&needle))
            })
            .collect();
        visible.sort_by(|a, b| game_cmp(a, b));
        visible
    }

    pub fn filter_count(&self, filter: RailFilter) -> usize {
        self.games
            .iter()
            .filter(|game| match filter {
                RailFilter::All => true,
                RailFilter::Supported => compatible(&game.compat.state),
                RailFilter::Installed => game.install.is_some(),
                RailFilter::SceneFeed => matches!(game.compat.state.as_str(), "scene-feed" | "scene-candidate"),
            })
            .count()
    }

    pub fn apply_scan(&mut self, result: ScanResult) {
        let mut games = result.scan.games.clone();
        games.extend(result.manual.clone());
        games.sort_by(game_cmp);
        self.scan = Some(result);
        self.games = games;
        self.scan_progress = None;
        self.phase = LoadPhase::Ready;
        self.ensure_selection();
        self.reload_proxies();
        if let Some(id) = self.selected_id.clone() {
            settings_state::load_settings(self, &id);
        }
    }

    // A scan running behind a cached list must not throw away a draft or a
    // selection the user made while it was checking folders.
    pub fn apply_refresh(&mut self, result: ScanResult) {
        let selected = self.selected_id.clone();
        let keep_selection = selected.as_ref().is_some_and(|id| {
            result.scan.games.iter().chain(result.manual.iter()).any(|game| &game.id == id)
        });
        let mut games = result.scan.games.clone();
        games.extend(result.manual.clone());
        games.sort_by(game_cmp);
        self.scan = Some(result);
        self.games = games;
        self.phase = LoadPhase::Ready;
        self.scanning = false;
        self.scan_progress = None;
        if keep_selection {
            return;
        }
        self.ensure_selection();
        self.reload_proxies();
        if let Some(id) = self.selected_id.clone() {
            settings_state::load_settings(self, &id);
        }
    }

    pub fn ensure_selection(&mut self) {
        if let Some(id) = &self.selected_id {
            if self.games.iter().any(|game| &game.id == id) {
                return;
            }
        }
        self.selected_id = self.games.first().map(|game| game.id.clone());
        self.selected_ids = self.selected_id.iter().cloned().collect();
        self.sync_selected_exe();
        self.default_scene_runtime();
    }

    pub fn select_game(&mut self, id: &str) {
        if self.selected_id.as_deref() == Some(id) {
            self.selected_ids = vec![id.to_string()];
            return;
        }
        self.selected_id = Some(id.to_string());
        self.selected_ids = vec![id.to_string()];
        self.sync_selected_exe();
        self.default_scene_runtime();
        self.dll_name = self
            .selected_game()
            .and_then(|game| game.install.as_ref())
            .map(|install| install.dll_name.clone())
            .unwrap_or_default();
        self.install_error = None;
        self.install_dialog = InstallDialogMode::None;
        self.proxy_menu_open = false;
        self.reload_proxies();
        settings_state::load_settings(self, id);
        self.tab = WorkspaceTab::Overview;
    }

    pub fn toggle_selected(&mut self, id: &str) {
        if let Some(index) = self.selected_ids.iter().position(|entry| entry == id) {
            self.selected_ids.remove(index);
        } else {
            self.selected_ids.push(id.to_string());
        }
    }

    pub fn select_range_ids(&mut self, id: &str, visible: &[String]) {
        let from = self.selected_id.as_deref().unwrap_or(id);
        let anchor = visible.iter().position(|game| game == from);
        let target = visible.iter().position(|game| game == id);
        match (anchor, target) {
            (Some(anchor), Some(target)) => {
                let (first, last) = if anchor <= target { (anchor, target) } else { (target, anchor) };
                self.selected_ids = visible[first..=last]
                    .iter()
                    .cloned()
                    .collect();
            }
            _ => self.select_game(id),
        }
    }

    pub fn select_with_mods(&mut self, id: &str, mods: Mods) {
        if mods.ctrl || mods.cmd {
            self.toggle_selected(id);
        } else if mods.shift {
            let visible: Vec<String> = self
                .visible_games()
                .into_iter()
                .map(|game| game.id.clone())
                .collect();
            self.select_range_ids(id, &visible);
        } else {
            self.request_select_game(id);
        }
    }

    pub fn request_select_game(&mut self, id: &str) {
        if self.selected_id.as_deref() == Some(id) {
            self.selected_ids = vec![id.to_string()];
            return;
        }
        if self.settings.dirty() {
            self.pending_intent = Some(PendingIntent::Select(id.to_string()));
            return;
        }
        self.select_game(id);
    }

    pub fn context_select(&mut self, id: &str) {
        if !self.selected_ids.iter().any(|entry| entry == id) {
            self.selected_ids = vec![id.to_string()];
        }
    }

    pub fn clear_selection(&mut self) {
        self.selected_ids = self.selected_id.iter().cloned().collect();
    }

    pub fn sync_selected_exe(&mut self) {
        self.selected_exe = self
            .selected_game()
            .map(|game| game.exe_path.clone().or_else(|| game.exe_candidates.first().map(|exe| exe.path.clone())))
            .unwrap_or(None);
    }

    pub fn replace_game(&mut self, entry: GameEntry) {
        let was_selected = self.selected_id.as_deref() == Some(entry.id.as_str());
        if let Some(existing) = self.games.iter_mut().find(|game| game.id == entry.id) {
            *existing = entry.clone();
        } else {
            self.games.push(entry.clone());
        }
        if let Some(result) = &mut self.scan {
            for game in &mut result.scan.games {
                if game.id == entry.id {
                    *game = entry.clone();
                }
            }
            for game in &mut result.manual {
                if game.id == entry.id {
                    *game = entry.clone();
                }
            }
        }
        self.games.sort_by(game_cmp);
        if was_selected {
            self.sync_selected_exe();
            self.reload_proxies();
        }
        self.ensure_selection();
    }

    pub fn push_toast(&mut self, tx: &mut Tx, tone: ToastTone, message: impl Into<String>) {
        let expires = SystemTime::now() + Duration::from_secs(4);
        self.toast_seq = self.toast_seq.wrapping_add(1);
        self.toasts.push(Toast {
            id: self.toast_seq,
            tone,
            message: message.into(),
            expires,
        });
        if self.toasts.len() > 4 {
            let remove = self.toasts.len() - 4;
            self.toasts.drain(..remove);
        }
        self.toast_wake = Some(expires);
        tx.wake_at_wall_time(expires);
    }

    pub fn dismiss_toast(&mut self, id: u64) {
        self.toasts.retain(|toast| toast.id != id);
    }

    pub fn next_zoom(&mut self, delta: f32) {
        self.zoom = (self.zoom + delta).clamp(0.75, 1.75);
        prefs::UiPrefs::save_async(self.zoom);
    }

    pub fn set_zoom(&mut self, zoom: f32) {
        self.zoom = zoom.clamp(0.75, 1.75);
        prefs::UiPrefs::save_async(self.zoom);
    }

    pub fn start_launch(&mut self) {
        let Some(game) = self.selected_game().cloned() else { return };
        if game.exe_path.is_none() || self.launching {
            return;
        }
        let Some(handle) = self.handle.clone() else { return };
        self.launching = true;
        let _ = rune::task::spawn("launch game", move || {
            let result = app_core::launch_game(game.id.clone());
            handle.update_if(move |s: &mut UiState, tx: &mut Tx| {
                s.launching = false;
                if let Err(error) = result {
                    s.push_toast(tx, ToastTone::Error, format!("Could not launch the game: {error}"));
                }
                true
            });
        });
    }

    pub fn start_open_folder(&mut self) {
        let Some(game) = self.selected_game().cloned() else { return };
        if self.opening {
            return;
        }
        let Some(handle) = self.handle.clone() else { return };
        self.opening = true;
        let _ = rune::task::spawn("open game folder", move || {
            let result = app_core::open_path(game.install_dir.clone());
            handle.update_if(move |s: &mut UiState, tx: &mut Tx| {
                s.opening = false;
                if let Err(error) = result {
                    s.push_toast(tx, ToastTone::Error, format!("Could not open the folder: {error}"));
                }
                true
            });
        });
    }

    pub fn start_open_work_folder(&mut self) {
        let Some(handle) = self.handle.clone() else { return };
        let Some(game) = self.selected_game().cloned() else { return };
        let _ = rune::task::spawn("open mod folder", move || {
            let result = app_core::open_path(game.work_dir.clone());
            handle.update_if(move |s: &mut UiState, tx: &mut Tx| {
                if let Err(error) = result {
                    s.push_toast(tx, ToastTone::Error, format!("Could not open the folder: {error}"));
                }
                true
            });
        });
    }

    pub fn apply_selected_exe(&mut self) {
        let Some(game) = self.selected_game() else { return };
        if game.install.is_some() {
            self.selected_exe = game.exe_path.clone();
            return;
        }
        let Some(exe_path) = self.selected_exe.clone() else { return };
        if self.applying_exe || game.exe_path.as_deref() == Some(exe_path.as_str()) {
            return;
        }
        let Some(handle) = self.handle.clone() else { return };
        let game_id = game.id.clone();
        self.applying_exe = true;
        let _ = rune::task::spawn("set game executable", move || {
            let result = app_core::set_game_exe(game_id, exe_path);
            handle.update_if(move |s: &mut UiState, tx: &mut Tx| {
                s.applying_exe = false;
                match result {
                    Ok(entry) => {
                        s.replace_game(entry);
                        s.push_toast(tx, ToastTone::Ok, "Game executable set");
                    }
                    Err(error) => {
                        s.push_toast(tx, ToastTone::Error, format!("Could not set that executable: {error}"));
                    }
                }
                true
            });
        });
    }

    pub fn start_add_manual_game(&mut self, path: std::path::PathBuf) {
        if self.adding {
            return;
        }
        let Some(handle) = self.handle.clone() else { return };
        self.adding = true;
        let _ = rune::task::spawn("add game folder", move || {
            let result = app_core::add_manual_game(path.to_string_lossy().to_string());
            handle.update_if(move |s: &mut UiState, tx: &mut Tx| {
                s.adding = false;
                match result {
                    Ok(entry) => {
                        let name = entry.name.clone();
                        s.replace_game(entry.clone());
                        s.select_game(&entry.id);
                        s.push_toast(tx, ToastTone::Ok, format!("{name} added"));
                    }
                    Err(error) => {
                        s.push_toast(tx, ToastTone::Error, format!("Could not add that folder: {error}"));
                    }
                }
                true
            });
        });
    }

    pub fn ensure_cover(&mut self, game_id: &str) {
        if self.cover_cache.is_none() {
            return;
        }
        let Some(handle) = self.handle.clone() else { return };
        let Some(game) = self.games.iter().find(|game| game.id == game_id) else { return };
        if game.cover_urls.is_empty() {
            return;
        }
        let urls = game.cover_urls.clone();
        let id = game.id.clone();

        let finished = self
            .covers
            .get(&id)
            .is_some_and(|slot| slot.image.is_some() || slot.loading || slot.failed);
        if finished {
            if self.cover_lru.iter().any(|entry| entry == &id) {
                self.cover_lru.retain(|entry| entry != &id);
            }
            self.cover_lru.push_back(id);
            return;
        }
        match self.covers.get_mut(&id) {
            Some(slot) => slot.loading = true,
            None => {
                self.covers.insert(
                    id.clone(),
                    CoverSlot {
                        image: None,
                        loading: true,
                        failed: false,
                    },
                );
            }
        }
        self.cover_lru.push_back(id.clone());
        while self.cover_lru.len() > 36 {
            if let Some(old) = self.cover_lru.pop_front() {
                if old != self.selected_id.clone().unwrap_or_default() {
                    self.covers.remove(&old);
                } else {
                    self.cover_lru.push_back(old);
                    break;
                }
            }
        }

        let _ = rune::task::spawn("load game cover", move || {
            let mut result: Option<Vec<u8>> = None;
            for url in urls {
                let fetched: Result<Vec<u8>, String> = (|| {
                    let client = reqwest::blocking::Client::builder()
                        .user_agent("MFG-Unlocker-GUI")
                        .timeout(Duration::from_secs(20))
                        .build()
                        .map_err(|error| error.to_string())?;
                    let response = client
                        .get(&url)
                        .send()
                        .and_then(reqwest::blocking::Response::error_for_status)
                        .map_err(|error| error.to_string())?;
                    if response.content_length().is_some_and(|size| size > 4 * 1024 * 1024) {
                        return Err("cover is too large".to_string());
                    }
                    Ok(response.bytes().map_err(|error| error.to_string())?.to_vec())
                })();
                if let Ok(bytes) = fetched {
                    result = Some(bytes);
                    break;
                }
            }
            handle.update_if(move |s: &mut UiState, _tx: &mut Tx| {
                let Some(slot) = s.covers.get_mut(&id) else { return false };
                slot.loading = false;
                match result {
                    Some(bytes) => {
                        if let Some(cache) = &s.cover_cache {
                            slot.image = Some(cache.load_scaled(bytes, 230.0, 2.0));
                        }
                    }
                    None => slot.failed = true,
                }
                true
            });
        });
    }

    pub fn proxy_available(&self) -> bool {
        !self.proxy_loading && self.proxy_error.is_none() && !self.proxy_options.is_empty()
    }

    pub fn needs_replace(&self) -> bool {
        let Some(game) = self.selected_game() else { return false };
        let Some(install) = &game.install else { return false };
        let target_version = self.release.as_ref().map(|release| release.tag.as_str());
        install.dll_name != self.dll_name
            || install.version.as_deref() != target_version
            || (self.install_streamline && !game.compat.has_streamline_folder)
    }

    pub fn reload_proxies(&mut self) {
        if self.fixture_mode {
            return;
        }
        let Some(handle) = self.handle.clone() else { return };
        let Some(game) = self.selected_game().cloned() else {
            self.proxy_options.clear();
            self.proxy_error = None;
            self.proxy_loading = false;
            return;
        };
        self.proxy_ticket = self.proxy_ticket.wrapping_add(1);
        let ticket = self.proxy_ticket;
        self.proxy_loading = true;
        self.proxy_error = None;
        let game_id = game.id.clone();
        let _ = rune::task::spawn("read proxy names", move || {
            let result = app_core::proxy_names(game_id);
            handle.update_if(move |s: &mut UiState, _tx: &mut Tx| {
                if s.proxy_ticket != ticket {
                    return false;
                }
                s.proxy_loading = false;
                match result {
                    Ok(options) => {
                        let keep_current = options.iter().any(|option| option.name == s.dll_name);
                        if !keep_current {
                            s.dll_name = options.first().map(|option| option.name.clone()).unwrap_or_default();
                        }
                        s.proxy_options = options;
                        s.proxy_error = None;
                    }
                    Err(error) => {
                        s.proxy_options.clear();
                        s.dll_name.clear();
                        s.proxy_error = Some(error);
                    }
                }
                true
            });
        });
    }

    pub fn request_install(&mut self) {
        if !self.proxy_available() || self.install_busy.is_some() {
            return;
        }
        if self.needs_replace() {
            self.install_dialog = InstallDialogMode::Replace;
        } else {
            self.start_install();
        }
    }

    pub fn request_undo(&mut self) {
        if self.selected_game().is_some_and(|game| game.install.is_some()) && self.install_busy.is_none() {
            self.install_dialog = InstallDialogMode::Undo;
        }
    }

    pub fn cancel_install_dialog(&mut self) {
        if self.install_busy.is_none() {
            self.install_dialog = InstallDialogMode::None;
        }
    }

    pub fn start_install(&mut self) {
        if !self.proxy_available() || self.install_busy.is_some() {
            return;
        }
        let Some(handle) = self.handle.clone() else { return };
        let Some(game) = self.selected_game().cloned() else { return };
        let dll = self.dll_name.clone();
        let streamline = self.install_streamline;
        self.install_busy = Some(InstallBusy::Install);
        self.install_error = None;
        self.install_dialog = InstallDialogMode::None;
        let _ = rune::task::spawn("install mod", move || {
            let result = app_core::install_mod(game.id.clone(), dll.clone(), streamline);
            handle.update_if(move |s: &mut UiState, tx: &mut Tx| {
                s.install_busy = None;
                match result {
                    Ok(info) => {
                        if let Some(current) = s.games.iter().find(|entry| entry.id == game.id).cloned() {
                            let mut updated = current;
                            updated.compat.has_streamline_folder |= info.streamline;
                            updated.install = Some(info.clone());
                            s.replace_game(updated);
                        }
                        s.push_toast(tx, ToastTone::Ok, format!("{} installed for {}", info.dll_name, game.name));
                        s.default_scene_runtime();
                        s.reload_proxies();
                        wizard_state::open(s);
                    }
                    Err(error) => {
                        s.install_error = Some(error.clone());
                        s.push_toast(tx, ToastTone::Error, format!("Install failed: {error}"));
                    }
                }
                true
            });
        });
    }

    pub fn start_undo(&mut self) {
        if self.install_busy.is_some() {
            return;
        }
        let Some(handle) = self.handle.clone() else { return };
        let Some(game) = self.selected_game().cloned() else { return };
        self.install_busy = Some(InstallBusy::Undo);
        self.install_error = None;
        self.install_dialog = InstallDialogMode::None;
        let _ = rune::task::spawn("undo mod install", move || {
            let removed = app_core::uninstall_mod(game.id.clone());
            let refreshed = if removed.is_ok() {
                Some(app_core::rescan_game(game.id.clone()))
            } else {
                None
            };
            handle.update_if(move |s: &mut UiState, tx: &mut Tx| {
                s.install_busy = None;
                match removed {
                    Err(error) => {
                        s.install_error = Some(error.clone());
                        s.push_toast(tx, ToastTone::Error, format!("Undo failed: {error}"));
                    }
                    Ok(()) => {
                        match refreshed {
                            Some(Ok(entry)) => {
                                let restored = entry.install.clone();
                                s.replace_game(entry);
                                s.default_scene_runtime();
                                if let Some(build) = restored {
                                    s.push_toast(
                                        tx,
                                        ToastTone::Ok,
                                        format!("Older build restored: {}", build.version.unwrap_or_else(|| "unknown version".into())),
                                    );
                                } else {
                                    s.push_toast(tx, ToastTone::Ok, format!("Install undone for {}", game.name));
                                }
                            }
                            Some(Err(error)) => {
                                if let Some(mut current) = s.games.iter().find(|entry| entry.id == game.id).cloned() {
                                    current.install = None;
                                s.replace_game(current);
                                s.default_scene_runtime();
                                }
                                let message = format!("The mod was removed, but the folder could not be read again: {error}");
                                s.install_error = Some(message);
                                s.push_toast(tx, ToastTone::Warn, "Mod removed, but the game folder could not be re-read");
                            }
                            None => {}
                        }
                        s.reload_proxies();
                    }
                }
                true
            });
        });
    }
}

pub fn poll(state: &mut UiState, _now: f64, tx: &mut Tx) -> bool {
    let before = state.toasts.len();
    if !state.toasts.is_empty() {
        let now = SystemTime::now();
        state.toasts.retain(|toast| toast.expires > now);
        if let Some(next) = state.toasts.iter().map(|toast| toast.expires).min() {
            if state.toast_wake != Some(next) {
                state.toast_wake = Some(next);
                tx.wake_at_wall_time(next);
            }
        } else {
            state.toast_wake = None;
        }
    }
    let diag_changed = diagnostics_state::poll(state, tx);
    state.toasts.len() != before || diag_changed
}

fn group_rank(game: &GameEntry) -> u8 {
    if game.install.is_some() {
        0
    } else if compatible(&game.compat.state) {
        1
    } else {
        2
    }
}

fn compatible(state: &str) -> bool {
    matches!(state, "supported" | "likely" | "scene-feed" | "scene-candidate")
}

pub fn game_cmp(a: &GameEntry, b: &GameEntry) -> Ordering {
    group_rank(a)
        .cmp(&group_rank(b))
        .then_with(|| natural_cmp(&a.name, &b.name))
}

fn natural_cmp(a: &str, b: &str) -> Ordering {
    let mut ai = a.chars().peekable();
    let mut bi = b.chars().peekable();
    loop {
        match (ai.next(), bi.next()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(ac), Some(bc)) => {
                if ac.is_ascii_digit() && bc.is_ascii_digit() {
                    let mut an = ac.to_string();
                    let mut bn = bc.to_string();
                    while ai.peek().is_some_and(|c| c.is_ascii_digit()) {
                        an.push(ai.next().unwrap());
                    }
                    while bi.peek().is_some_and(|c| c.is_ascii_digit()) {
                        bn.push(bi.next().unwrap());
                    }
                    let an = an.trim_start_matches('0');
                    let bn = bn.trim_start_matches('0');
                    let ord = an.len().cmp(&bn.len()).then_with(|| an.cmp(bn));
                    if ord != Ordering::Equal {
                        return ord;
                    }
                } else {
                    let ord = ac.to_lowercase().next().cmp(&bc.to_lowercase().next());
                    if ord != Ordering::Equal {
                        return ord;
                    }
                }
            }
        }
    }
}

pub fn start_scan(state: &mut UiState, force: bool) {
    let Some(handle) = state.handle.clone() else { return };
    if state.scan.is_none() && !state.fixture_mode {
        if let Some(cached) = app_core::cached_scan() {
            state.apply_scan(cached);
        }
    }
    state.scanning = true;
    state.scan_ticket = state.scan_ticket.wrapping_add(1);
    let ticket = state.scan_ticket;
    state.scan_progress = Some(ScanProgress::stage("Checking the saved library"));
    if state.scan.is_none() {
        state.phase = LoadPhase::Loading;
    }
    let first_run = !state.auto_update_started;
    let progress_handle = handle.clone();
    let progress = move |update: ScanProgress| {
        let _ = progress_handle.update_if(move |s: &mut UiState, _tx: &mut Tx| {
            if s.scan_ticket != ticket || !s.scanning {
                return false;
            }
            s.scan_progress = Some(update);
            true
        });
    };
    let _ = rune::task::spawn("scan games", move || {
        let result = app_core::scan_all_reporting(force, progress);
        handle.update_if(move |s: &mut UiState, tx: &mut Tx| {
            if s.scan_ticket != ticket {
                return false;
            }
            s.scanning = false;
            s.scan_progress = None;
            let was_refresh = s.refreshing;
            s.refreshing = false;
            let had_library = s.scan.is_some();
            match result {
                Ok(scan) => {
                    if had_library {
                        s.apply_refresh(scan);
                    } else {
                        s.apply_scan(scan);
                    }
                    tx.instant();
                }
                Err(error) => {
                    if s.scan.is_some() {
                        s.push_toast(tx, ToastTone::Error, format!("Scan failed: {error}"));
                    } else {
                        s.phase = LoadPhase::Error(error);
                    }
                }
            }
            if first_run && !s.auto_update_started {
                s.auto_update_started = true;
                start_auto_update(s, true);
                start_app_update_check(s);
            }
            if was_refresh {
                start_auto_update(s, true);
                start_app_update_check(s);
            }
            true
        });
    });
}

pub fn start_auto_update(state: &mut UiState, refresh: bool) {
    if state.auto_update_busy {
        return;
    }
    let Some(handle) = state.handle.clone() else { return };
    state.auto_update_busy = true;
    state.auto_update_ticket = state.auto_update_ticket.wrapping_add(1);
    let ticket = state.auto_update_ticket;
    let _ = rune::task::spawn("check mod release", move || {
        let report = app_core::auto_update(refresh);
        handle.update_if(move |s: &mut UiState, tx: &mut Tx| {
            if s.auto_update_ticket != ticket {
                return false;
            }
            s.auto_update_busy = false;
            match report {
                Ok(report) => apply_auto_update(s, report, tx),
                Err(error) => {
                    s.updating_all = false;
                    s.release_failed = true;
                    s.push_toast(tx, ToastTone::Error, error);
                }
            }
            true
        });
    });
}

fn apply_auto_update(state: &mut UiState, report: AutoUpdateReport, tx: &mut Tx) {
    state.updating_all = false;
    match &report.release {
        Some(release) => {
            state.release = Some(release.clone());
            state.release_failed = false;
        }
        None => state.release_failed = true,
    }

    if report.updated.len() == 1 {
        state.push_toast(
            tx,
            ToastTone::Ok,
            format!("Mod updated to {}", report.updated[0].to),
        );
    } else if report.updated.len() > 1 {
        state.push_toast(
            tx,
            ToastTone::Ok,
            format!("{} games updated to {}", report.updated.len(), report.updated[0].to),
        );
    } else if report.downloaded {
        let message = match &report.release {
            Some(release) => format!("Downloaded MFG Unlocker {}", release.tag),
            None => "Downloaded the newest MFG Unlocker build".to_string(),
        };
        state.push_toast(tx, ToastTone::Info, message);
    }
    if let Some(first) = report.failed.first() {
        let message = if report.failed.len() > 2 {
            format!("{first} (+{} more)", report.failed.len() - 1)
        } else {
            first.clone()
        };
        state.push_toast(tx, ToastTone::Warn, message);
    }
    for UpdatedGame { game_id, .. } in &report.updated {
        refresh_game(state, game_id.clone());
    }
    if state.release.is_some() && report.updated.iter().any(|item| item.game_id == state.selected_id.clone().unwrap_or_default()) {
        // the selected game's install details arrive through refresh_game
    }
}

pub fn refresh_game(state: &mut UiState, game_id: String) {
    let Some(handle) = state.handle.clone() else { return };
    state.rescan_ticket = state.rescan_ticket.wrapping_add(1);
    let id = game_id.clone();
    let _ = rune::task::spawn("refresh game", move || {
        let result = app_core::rescan_game(game_id);
        handle.update_if(move |s: &mut UiState, tx: &mut Tx| {
            match result {
                Ok(entry) => {
                    s.replace_game(entry);
                    true
                }
                Err(error) => {
                    s.push_toast(tx, ToastTone::Warn, error);
                    true
                }
            }
        });
    });
    let _ = id;
}

pub fn start_app_update_check(state: &mut UiState) {
    if state.app_check_busy {
        return;
    }
    let Some(handle) = state.handle.clone() else { return };
    state.app_check_busy = true;
    state.app_check_ticket = state.app_check_ticket.wrapping_add(1);
    let ticket = state.app_check_ticket;
    let _ = rune::task::spawn("check app release", move || {
        let result = app_core::app_update_check();
        handle.update_if(move |s: &mut UiState, _tx: &mut Tx| {
            if s.app_check_ticket != ticket {
                return false;
            }
            s.app_check_busy = false;
            if let Ok(update) = result {
                if update.available {
                    s.app_update = Some(update);
                    return true;
                }
            }
            false
        });
    });
}

pub fn dismiss_app_update(state: &mut UiState) {
    if !state.app_update_installing {
        state.app_update = None;
        state.app_update_error = None;
    }
}

pub fn install_app_update(state: &mut UiState) {
    if state.app_update_installing {
        return;
    }
    let Some(handle) = state.handle.clone() else { return };
    state.app_update_installing = true;
    state.app_update_error = None;
    let _ = rune::task::spawn("install app update", move || {
        let result = app_core::app_update_install();
        handle.update_if(move |s: &mut UiState, tx: &mut Tx| {
            match result {
                Ok(()) => {
                    s.app_update_installing = false;
                    tx.quit();
                }
                Err(error) => {
                    s.app_update_installing = false;
                    s.app_update_error = Some(error);
                }
            }
            true
        });
    });
}

pub fn start_refresh(state: &mut UiState) {
    if state.refreshing || state.scanning {
        return;
    }
    state.refreshing = true;
    start_scan(state, true);
}

pub fn request_refresh(state: &mut UiState) {
    if state.settings.dirty() {
        state.pending_intent = Some(PendingIntent::Rescan);
    } else {
        start_refresh(state);
    }
}
