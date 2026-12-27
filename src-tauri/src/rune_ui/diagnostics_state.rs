use std::time::{Duration, Instant};

use rune::{FileDialogOptions, TextEdit, Tx};

use crate::app_core;
use crate::model::{LogFile, StatusSummary};

use super::state::{ToastTone, UiState};

#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub(super) enum Page {
    #[default]
    Overview,
    Details,
    Excerpt,
    Live,
    Runtime,
    Latency,
    Logs,
}

pub struct DiagnosticsUi {
    pub back_to_mod: bool,
    pub trend: Vec<(u64,f32,f32)>,
    pub page: Page,
    pub search: TextEdit,
    pub external: Option<std::path::PathBuf>,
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
            trend: Vec::new(),
            back_to_mod: false,
            page: Page::Overview,
            search: TextEdit::default(),
            external: None,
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

impl DiagnosticsUi {
    pub(super) fn observe(&mut self, status: StatusSummary) {
        if self.status.as_ref().is_none_or(|last|last.pid!=status.pid || last.protocol_version!=status.protocol_version)
            || self.trend.last().is_some_and(|p|status.heartbeat.abs_diff(p.0)>90) || !status.live() {
            self.trend.clear();
        }
        if status.live() && status.has("realFpsMilli") && status.has("dlssFpsMilli")
            && self.trend.last().is_none_or(|p|p.0<status.heartbeat) {
            self.trend.push((status.heartbeat,status.real_fps,status.dlss_fps));
            if self.trend.len()>30 {self.trend.remove(0);}
        }
        self.status=Some(status);
        self.status_error=None;
    }
}

pub fn activate(state: &mut UiState, page:Page) {
    state.diag.page=page;
    state.diag.search.replace_text("");
    state.sessions.cursor=None;
    state.diag.pending = true;
}

pub fn disconnect(state:&mut UiState) {
    state.diag.status_ticket=state.diag.status_ticket.wrapping_add(1);
    state.diag.external=None;
    state.diag.trend.clear();
    state.diag.status=None;
    state.diag.status_error=None;
    state.diag.status_loading=false;
    state.diag.pending=true;
}

pub fn choose_status(state: &mut UiState, tx:&mut Tx) {
    if state.fixture_mode {return;}
    let options=FileDialogOptions {title:"Open status file".into(),add_to_recent:false,..FileDialogOptions::default()}.filter("Mod status", &["json"]);
    tx.open_file(options,|s:&mut UiState,result,_| match result {
        Ok(Some(path))=>{
            disconnect(s);
            s.diag.external=Some(path);
        }
        Ok(None)=>(),
        Err(e)=>s.diag.status_error=Some(e.to_string()),
    });
}

pub fn choose_logs(state: &mut UiState, tx:&mut Tx) {
    if state.fixture_mode {return;}
    let options=FileDialogOptions {title:"Open logs".into(),add_to_recent:false,..FileDialogOptions::default()}.filter("Session logs", &["log","txt"]);
    tx.open_files(options,|s:&mut UiState,result,_| {
        let paths=match result {
            Ok(Some(paths))=>paths,
            Ok(None)=>return,
            Err(error)=>{s.diag.files_error=Some(error.to_string());return;}
        };
        let Some(handle)=s.handle.clone() else {return};
        s.diag.files_ticket=s.diag.files_ticket.wrapping_add(1);
        let ticket=s.diag.files_ticket;
        s.diag.files_loading=true;
        s.diag.files_error=None;
        let task=rune::task::spawn("Inspect selected logs",move || {
            let mut files: Vec<_>=paths.into_iter().filter_map(|path| {
                let info=path.metadata().ok()?;
                if !info.is_file() {return None;}
                Some(LogFile {name:path.file_name()?.to_string_lossy().into_owned(),path:path.to_string_lossy().into_owned(),size_bytes:info.len(),
                    modified:info.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs()})
            }).collect();
            files.sort_by_key(|file|std::cmp::Reverse(file.modified));
            handle.update_if(move |s:&mut UiState,_:&mut Tx| {
                if ticket!=s.diag.files_ticket {return false;}
                s.diag.files_loading=false;
                s.diag.files=files;
                if let Some(first)=s.diag.files.first() {open_log(s,first.path.clone());}
                else {s.diag.files_error=Some("Could not read the selected files.".into());}
                true
            });
        });
        if task.is_err() {s.diag.files_loading=false;s.diag.files_error=Some("Could not start the log reader.".into());}
    });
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
    let external=state.diag.external.clone();
    let task = rune::task::spawn("read mod status", move || {
        let result = if let Some(path)=&external {
            crate::status::read_file(path).filter(|v|v.heartbeat>0).map(Some)
                .ok_or_else(||"Choose a status JSON under 2 MiB with a heartbeat. Retrying in 2 seconds.".to_owned())
        } else { app_core::read_status(gid.clone()) };
        handle.update_if(move |s: &mut UiState, _tx: &mut Tx| {
            if s.diag.status_ticket != ticket || s.selected_id.as_deref() != Some(gid.as_str()) {
                return false;
            }
            s.diag.status_loading = false;
            match result {
                Ok(Some(status)) => {
                    if external.is_none() {
                        if let Some(run)=s.sessions.runs.get_mut(&gid) {run.observe(&status);}
                    }
                    s.diag.observe(status);
                }
                Ok(None) => {
                    s.diag.trend.clear();
                    s.diag.status = None;
                    s.diag.status_error = None;
                }
                Err(error) => {s.diag.trend.clear(); s.diag.status=None; s.diag.status_error = Some(error);}
            }
            true
        });
    });
    if let Err(e)=task {state.diag.status_loading=false;state.diag.status_error=Some(e.to_string());}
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
    state.diag.search.replace_text("");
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
        disconnect(state);
        state.diag.files_ticket=state.diag.files_ticket.wrapping_add(1);
        state.diag.log_ticket=state.diag.log_ticket.wrapping_add(1);
        state.diag.log_loading=false;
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
    false
}
