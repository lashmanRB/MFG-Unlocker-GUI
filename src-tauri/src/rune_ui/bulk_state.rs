use rune::Tx;

use crate::app_core;
use crate::model::ProxyOption;

use super::state::UiState;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BulkMode {
    Install,
    Uninstall,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BulkPhase {
    LoadingNames,
    Names,
    Confirm,
    Running,
    Done,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowStatus {
    Pending,
    Running,
    Ok,
    Failed,
}

pub struct BulkRow {
    pub game_id: String,
    pub name: String,
    pub subtitle: String,
    pub names: Vec<ProxyOption>,
    pub choice: String,
    pub status: RowStatus,
    pub message: Option<String>,
    pub outcome: String,
    pub streamline: bool,
}

pub struct BulkUi {
    pub mode: BulkMode,
    pub phase: BulkPhase,
    pub rows: Vec<BulkRow>,
    pub ticket: u64,
}

fn make_row(state: &UiState, id: &str, mode: BulkMode) -> Option<BulkRow> {
    let game = state.games.iter().find(|game| game.id == id)?;
    let subtitle = match (&game.install, mode) {
        (Some(install), BulkMode::Uninstall) => {
            let mut text = format!(
                "{} {}",
                install.dll_name,
                install.version.clone().unwrap_or_else(|| "unknown version".to_string())
            );
            if let Some(previous) = &install.previous {
                text.push_str(&format!(
                    ", restores {}",
                    previous.version.clone().unwrap_or_else(|| "the previous build".to_string())
                ));
            } else if install.bink_backup.is_some() {
                text.push_str(", restores the game's Bink DLL");
            }
            text
        }
        (None, BulkMode::Uninstall) => "no install".to_string(),
        _ => String::new(),
    };
    let outcome = match &game.install {
        Some(install) if mode == BulkMode::Uninstall => install
            .previous
            .as_ref()
            .map(|previous| {
                format!(
                    "restored {}",
                    previous
                        .version
                        .clone()
                        .unwrap_or_else(|| "the previous build".to_string())
                )
            })
            .unwrap_or_else(|| "removed".to_string()),
        _ => String::new(),
    };
    Some(BulkRow {
        game_id: game.id.clone(),
        name: game.name.clone(),
        subtitle,
        names: Vec::new(),
        choice: String::new(),
        status: RowStatus::Pending,
        message: None,
        outcome,
        streamline: mode == BulkMode::Install && state.scene_runtime_recommended(game),
    })
}

pub fn begin_install(state: &mut UiState, ids: Vec<String>) {
    if ids.is_empty() {
        return;
    }
    let rows: Vec<BulkRow> = ids
        .iter()
        .filter_map(|id| make_row(state, id, BulkMode::Install))
        .collect();
    if rows.is_empty() {
        return;
    }
    state.bulk = Some(BulkUi {
        mode: BulkMode::Install,
        phase: BulkPhase::LoadingNames,
        rows,
        ticket: state.bulk_ticket,
    });
    state.bulk_ticket = state.bulk_ticket.wrapping_add(1);
    let ticket = state.bulk_ticket;
    if let Some(bulk) = &mut state.bulk {
        bulk.ticket = ticket;
    }
    if state.fixture_mode {
        return;
    }
    let Some(handle) = state.handle.clone() else { return };
    let ids: Vec<String> = state
        .bulk
        .as_ref()
        .map(|bulk| bulk.rows.iter().map(|row| row.game_id.clone()).collect())
        .unwrap_or_default();
    let _ = rune::task::spawn("bulk proxy names", move || {
        let mut results = Vec::new();
        for id in ids {
            results.push((id.clone(), app_core::proxy_names(id)));
        }
        handle.update_if(move |s: &mut UiState, _tx: &mut Tx| {
            let Some(bulk) = &mut s.bulk else { return false };
            if bulk.ticket != ticket {
                return false;
            }
            for (id, result) in results {
                if let Some(row) = bulk.rows.iter_mut().find(|row| row.game_id == id) {
                    match result {
                        Ok(names) => {
                            row.choice = names.first().map(|option| option.name.clone()).unwrap_or_default();
                            row.names = names;
                            row.message = None;
                        }
                        Err(error) => {
                            row.names.clear();
                            row.choice.clear();
                            row.message = Some(error);
                        }
                    }
                }
            }
            bulk.phase = BulkPhase::Names;
            true
        });
    });
}

pub fn begin_uninstall(state: &mut UiState, ids: Vec<String>) {
    let rows: Vec<BulkRow> = ids
        .iter()
        .filter_map(|id| make_row(state, id, BulkMode::Uninstall))
        .collect();
    if rows.is_empty() {
        return;
    }
    state.bulk_ticket = state.bulk_ticket.wrapping_add(1);
    let ticket = state.bulk_ticket;
    state.bulk = Some(BulkUi {
        mode: BulkMode::Uninstall,
        phase: BulkPhase::Confirm,
        rows,
        ticket,
    });
}

pub fn selected_install_ids(state: &UiState) -> Vec<String> {
    state
        .games
        .iter()
        .filter(|game| state.selected_ids.iter().any(|id| id == &game.id) && game.install.is_none())
        .map(|game| game.id.clone())
        .collect()
}

pub fn selected_uninstall_ids(state: &UiState) -> Vec<String> {
    state
        .games
        .iter()
        .filter(|game| state.selected_ids.iter().any(|id| id == &game.id) && game.install.is_some())
        .map(|game| game.id.clone())
        .collect()
}

pub fn start_run(state: &mut UiState) {
    let Some(bulk) = &mut state.bulk else { return };
    if bulk.phase != BulkPhase::Names && bulk.phase != BulkPhase::Confirm {
        return;
    }
    if state.fixture_mode {
        return;
    }
    let Some(handle) = state.handle.clone() else { return };
    let ticket = bulk.ticket;
    let mode = bulk.mode;
    bulk.phase = BulkPhase::Running;
    let jobs: Vec<(String, String, bool)> = bulk
        .rows
        .iter()
        .map(|row| (row.game_id.clone(), row.choice.clone(), row.streamline))
        .collect();
    let _ = rune::task::spawn("bulk mod operation", move || {
        for (game_id, choice, streamline) in jobs {
            let failed_no_name = mode == BulkMode::Install && choice.is_empty();
            if failed_no_name {
                handle.update_if(move |s: &mut UiState, _tx: &mut Tx| {
                    let Some(bulk) = &mut s.bulk else { return false };
                    if bulk.ticket != ticket {
                        return false;
                    }
                    if let Some(row) = bulk.rows.iter_mut().find(|row| row.game_id == game_id) {
                        row.status = RowStatus::Failed;
                        row.message = Some("no free proxy name".to_string());
                    }
                    true
                });
                continue;
            }
            let id_for_start = game_id.clone();
            handle.update_if(move |s: &mut UiState, _tx: &mut Tx| {
                let Some(bulk) = &mut s.bulk else { return false };
                if bulk.ticket != ticket {
                    return false;
                }
                if let Some(row) = bulk.rows.iter_mut().find(|row| row.game_id == id_for_start) {
                    row.status = RowStatus::Running;
                }
                true
            });
            match mode {
                BulkMode::Install => {
                    let result = app_core::install_mod(game_id.clone(), choice.clone(), streamline);
                    handle.update_if(move |s: &mut UiState, _tx: &mut Tx| {
                        let Some(bulk) = &mut s.bulk else { return false };
                        if bulk.ticket != ticket {
                            return false;
                        }
                        match result {
                            Ok(info) => {
                                if let Some(row) = bulk.rows.iter_mut().find(|row| row.game_id == game_id) {
                                    row.status = RowStatus::Ok;
                                    row.message = Some(info.dll_name.clone());
                                    row.outcome = info.dll_name.clone();
                                }
                                if let Some(current) = s.games.iter().find(|game| game.id == game_id).cloned() {
                                    let mut updated = current;
                                    updated.compat.has_streamline_folder |= info.streamline;
                                    updated.install = Some(info);
                                    s.replace_game(updated);
                                }
                            }
                            Err(error) => {
                                if let Some(row) = bulk.rows.iter_mut().find(|row| row.game_id == game_id) {
                                    row.status = RowStatus::Failed;
                                    row.message = Some(error);
                                }
                            }
                        }
                        true
                    });
                }
                BulkMode::Uninstall => {
                    let removed = app_core::uninstall_mod(game_id.clone());
                    let refreshed = if removed.is_ok() {
                        Some(app_core::rescan_game(game_id.clone()))
                    } else {
                        None
                    };
                    handle.update_if(move |s: &mut UiState, _tx: &mut Tx| {
                        let Some(bulk) = &s.bulk else { return false };
                        if bulk.ticket != ticket {
                            return false;
                        }
                        match removed {
                            Err(error) => {
                                if let Some(bulk) = &mut s.bulk {
                                    if let Some(row) = bulk.rows.iter_mut().find(|row| row.game_id == game_id) {
                                        row.status = RowStatus::Failed;
                                        row.message = Some(error);
                                    }
                                }
                            }
                            Ok(()) => {
                                if let Some(bulk) = &mut s.bulk {
                                    if let Some(row) = bulk.rows.iter_mut().find(|row| row.game_id == game_id) {
                                        row.status = RowStatus::Ok;
                                        row.message = None;
                                    }
                                }
                                match refreshed {
                                    Some(Ok(entry)) => s.replace_game(entry),
                                    Some(Err(error)) => {
                                        if let Some(mut current) = s.games.iter().find(|game| game.id == game_id).cloned() {
                                            current.install = None;
                                            s.replace_game(current);
                                        }
                                        if let Some(bulk) = &mut s.bulk {
                                            if let Some(row) = bulk.rows.iter_mut().find(|row| row.game_id == game_id) {
                                                row.status = RowStatus::Failed;
                                                row.message = Some(error);
                                            }
                                        }
                                    }
                                    None => {}
                                }
                            }
                        }
                        true
                    });
                }
            }
        }
        handle.update_if(move |s: &mut UiState, _tx: &mut Tx| {
            let Some(bulk) = &mut s.bulk else { return false };
            if bulk.ticket != ticket {
                return false;
            }
            bulk.phase = BulkPhase::Done;
            true
        });
    });
}

pub fn close(state: &mut UiState) {
    if state.bulk.as_ref().is_some_and(|bulk| bulk.phase != BulkPhase::Running) {
        state.bulk = None;
    }
}

pub fn set_choice(state: &mut UiState, index: usize, name: String) {
    if let Some(bulk) = &mut state.bulk {
        if let Some(row) = bulk.rows.get_mut(index) {
            row.choice = name;
        }
    }
}

pub fn proxy_suffix(option: &ProxyOption) -> &'static str {
    match option.state.as_str() {
        "free" => "",
        "ours" => " (ours)",
        "bink" => " (bink)",
        _ => "",
    }
}
