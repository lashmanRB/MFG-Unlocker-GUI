use std::time::{Duration, Instant};

use rune::Tx;

use crate::app_core;
use crate::model::{LogFile, StatusSummary};

use super::state::{ToastTone, UiState};

pub struct DiagnosticsUi {
    pub game_id: Option<String>,
    pub active: bool,
    pub pending: bool,
    pub status: Option<StatusSummary>,
    pub status_loading: bool,
    pub status_error: Option<String>,
    pub status_ticket: u64,
    pub next_status: Option<Instant>,
    pub files: Vec<LogFile>,
    pub files_loading: bool,
    pub files_error: Option<String>,
    pub files_ticket: u64,
    pub files_loaded_for: Option<String>,
    pub selected_log: Option<String>,
    pub log_text: String,
    pub log_loading: bool,
    pub log_error: Option<String>,
    pub log_ticket: u64,
}

impl Default for DiagnosticsUi {
    fn default() -> Self {
        Self {
            game_id: None,
            active: false,
            pending: false,
            status: None,
            status_loading: false,
            status_error: None,
            status_ticket: 0,
            next_status: None,
            files: Vec::new(),
            files_loading: false,
            files_error: None,
            files_ticket: 0,
            files_loaded_for: None,
            selected_log: None,
            log_text: String::new(),
            log_loading: false,
            log_error: None,
            log_ticket: 0,
        }
    }
}

pub fn activate(state: &mut UiState) {
    state.diag.pending = true;
}

fn start_status(state: &mut UiState) {
    if state.fixture_mode {
        return;
    }
    let Some(handle) = state.handle.clone() else { return };
    let Some(game_id) = state.selected_id.clone() else { return };
    state.diag.status_ticket = state.diag.status_ticket.wrapping_add(1);
    let ticket = state.diag.status_ticket;
    state.diag.status_loading = true;
    state.diag.next_status = Some(Instant::now() + Duration::from_secs(2));
    let gid = game_id.clone();
    let _ = rune::task::spawn("read mod status", move || {
        let result = app_core::read_status(gid.clone());
        handle.update_if(move |s: &mut UiState, _tx: &mut Tx| {
            if s.diag.status_ticket != ticket || s.selected_id.as_deref() != Some(gid.as_str()) {
                return false;
            }
            s.diag.status_loading = false;
            match result {
                Ok(Some(status)) => {
                    s.diag.status = Some(status);
                    s.diag.status_error = None;
                }
                Ok(None) => {
                    s.diag.status = None;
                    s.diag.status_error = None;
                }
                Err(error) => s.diag.status_error = Some(error),
            }
            true
        });
    });
}

fn start_log_files(state: &mut UiState) {
    if state.fixture_mode {
        return;
    }
    let Some(handle) = state.handle.clone() else { return };
    let Some(game_id) = state.selected_id.clone() else { return };
    state.diag.files_ticket = state.diag.files_ticket.wrapping_add(1);
    let ticket = state.diag.files_ticket;
    state.diag.files_loading = true;
    state.diag.files_error = None;
    state.diag.files_loaded_for = Some(game_id.clone());
    let gid = game_id.clone();
    let _ = rune::task::spawn("list mod logs", move || {
        let result = app_core::list_logs(gid.clone());
        handle.update_if(move |s: &mut UiState, _tx: &mut Tx| {
            if s.diag.files_ticket != ticket || s.selected_id.as_deref() != Some(gid.as_str()) {
                return false;
            }
            s.diag.files_loading = false;
            match result {
                Ok(mut files) => {
                    files.sort_by(|a, b| b.modified.cmp(&a.modified));
                    s.diag.files = files;
                    s.diag.files_error = None;
                    if let Some(first) = s.diag.files.first() {
                        let path = first.path.clone();
                        open_log(s, path);
                    }
                }
                Err(error) => {
                    s.diag.files.clear();
                    s.diag.files_error = Some(error);
                }
            }
            true
        });
    });
}

pub fn open_log(state: &mut UiState, path: String) {
    let Some(handle) = state.handle.clone() else { return };
    state.diag.log_ticket = state.diag.log_ticket.wrapping_add(1);
    let ticket = state.diag.log_ticket;
    state.diag.selected_log = Some(path.clone());
    state.diag.log_loading = true;
    state.diag.log_error = None;
    state.diag.log_text.clear();
    let target = path.clone();
    let _ = rune::task::spawn("read mod log", move || {
        let result = app_core::read_log(target, None);
        handle.update_if(move |s: &mut UiState, _tx: &mut Tx| {
            if s.diag.log_ticket != ticket || s.diag.selected_log.as_deref() != Some(path.as_str()) {
                return false;
            }
            s.diag.log_loading = false;
            match result {
                Ok(text) => {
                    s.diag.log_text = text;
                    s.diag.log_error = None;
                }
                Err(error) => {
                    s.diag.log_text.clear();
                    s.diag.log_error = Some(error);
                }
            }
            true
        });
    });
}

pub fn copy_log(state: &mut UiState, tx: &mut Tx) {
    if state.diag.log_text.is_empty() {
        return;
    }
    tx.copy(state.diag.log_text.clone());
    state.push_toast(tx, ToastTone::Ok, "Log copied to the clipboard");
}

pub fn poll(state: &mut UiState, tx: &mut Tx) -> bool {
    let active = state.tab == super::state::WorkspaceTab::Diagnostics;
    let selected = state.selected_id.clone();
    if !active || selected.is_none() {
        state.diag.active = false;
        return false;
    }
    let game_id = selected.unwrap_or_default();
    if !state.diag.active || state.diag.game_id.as_deref() != Some(game_id.as_str()) {
        state.diag.active = true;
        state.diag.game_id = Some(game_id.clone());
        state.diag.status = None;
        state.diag.status_error = None;
        state.diag.next_status = None;
        state.diag.files.clear();
        state.diag.files_error = None;
        state.diag.files_loaded_for = None;
        state.diag.selected_log = None;
        state.diag.log_text.clear();
        state.diag.log_error = None;
        state.diag.pending = true;
    }
    if state.fixture_mode {
        return false;
    }
    let now = Instant::now();
    if state.diag.pending {
        state.diag.pending = false;
        start_status(state);
        if state.diag.files_loaded_for.as_deref() != Some(game_id.as_str()) {
            start_log_files(state);
        }
    } else if state.diag.next_status.is_none_or(|next| now >= next) && !state.diag.status_loading {
        start_status(state);
    }
    tx.wake_after(Duration::from_millis(2000));
    true
}
