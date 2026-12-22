use crate::compat;
use crate::dlss5;
use crate::gamedir;
use crate::appupdate;
use crate::install;
use crate::model::{
    normalize_path, ApplyResult, AutoUpdateReport, ExeCandidate, GameEntry, GameSettings,
    InstallInfo, LogFile, ProxyOption, ReleaseInfo, ScanProgress, ScanResult, StatusSummary,
    SteamLibrary, SteamScan, StoredGame, Store, UpdatedGame, LOG_PREFIX, MOD_DATA_DIR,
    STREAMLINE_DIR,
};
use crate::nvidia;
use crate::portable;
use crate::release;
use crate::settings;
use crate::status;
use crate::steam;
use crate::store;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
const WORKERS: usize = 6;
const MAX_EXES: usize = 24;
const SCAN_CACHE_TTL_SECONDS: u64 = 7 * 24 * 60 * 60;

// Scans, installs and edits each load the store, change it and write it back.
// Keep those read-modify-write cycles from interleaving when two workers run.
static STATE_LOCK: Mutex<()> = Mutex::new(());

fn with_state_lock<T>(work: impl FnOnce() -> T) -> T {
    let _guard = STATE_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    work()
}

pub fn app_update_check() -> Result<appupdate::AppUpdate, String> {
    appupdate::check()
}

// Downloads the release, puts it where the running exe sits and asks the window
// to close: the close path saves the window rectangle, and the waiter that was
// started here launches the new file once this process is gone.
pub fn app_update_install() -> Result<(), String> {
    let update = appupdate::check()?;
    if !update.available {
        return Err("This is already the newest version.".to_string());
    }
    let dir = portable::data_dir()?;
    let exe = std::env::current_exe().map_err(|error| format!("cannot find the running app: {error}"))?;
    appupdate::prepare(&dir, &update, &exe)?;
    appupdate::relaunch(&exe)?;
    Ok(())
}

fn game_id_for(install_dir: &Path) -> String {
    format!("game:{}", normalize_path(&install_dir.to_string_lossy()))
}

// Plain CDN paths for the 460x215 cover. The store API header for the title is
// put in front of these later; the hero art at the end is only a last resort,
// it is a wide background, not a cover.
fn cover_urls(app_id: Option<u32>) -> Vec<String> {
    let Some(id) = app_id else {
        return Vec::new();
    };
    ["header.jpg", "capsule_616x353.jpg", "library_hero.jpg"]
        .iter()
        .map(|name| format!("https://cdn.akamai.steamstatic.com/steam/apps/{id}/{name}"))
        .collect()
}

fn folder_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_default()
}

fn exe_dir_of(exe_path: Option<&str>) -> Option<PathBuf> {
    let path = Path::new(exe_path?);
    let parent = path.parent()?;
    parent.exists().then(|| parent.to_path_buf())
}

fn make_entry(
    name: &str,
    source: &str,
    app_id: Option<u32>,
    install_dir: &Path,
    size: Option<u64>,
    library: Option<String>,
    stored: Option<&StoredGame>,
    nvidia_list: &crate::nvidia::Index,
) -> GameEntry {
    let candidates = gamedir::find_executables(install_dir, MAX_EXES);
    let stored_exe = stored
        .and_then(|record| record.exe_path.clone())
        .filter(|path| Path::new(path).exists());
    let picked = stored_exe.or_else(|| {
        gamedir::pick_default_exe(&candidates, name, &folder_name(install_dir))
            .map(|found| found.path.to_string_lossy().to_string())
    });
    let exe_dir = exe_dir_of(picked.as_deref());
    let target = gamedir::probe_target(picked.as_deref().map(Path::new));
    let mut report = compat::classify_with_target(install_dir, exe_dir.as_deref(), &target);

    // NVIDIA's list settles the "Frame Generation comes from the NVIDIA app"
    // case, where there is nothing to probe beside the executable.
    if let Some(entry) = nvidia_list.tier_for(name) {
        report.nvidia_tier = entry.tier;
        report.nvidia_name = Some(entry.name.clone());
        if report.state == "unknown" || report.state == "no-frame-gen" {
            report.state = "likely".to_string();
            report.notes.push(format!(
                "NVIDIA lists {} for this title ({}), so the Frame Generation files may come from the NVIDIA app rather than the game folder.",
                crate::nvidia::tier_label(entry.tier),
                entry.name
            ));
        }
    }

    let work_dir = exe_dir
        .clone()
        .unwrap_or_else(|| install_dir.to_path_buf());

    GameEntry {
        id: game_id_for(install_dir),
        name: name.to_string(),
        source: source.to_string(),
        app_id,
        install_dir: install_dir.to_string_lossy().to_string(),
        work_dir: work_dir.to_string_lossy().to_string(),
        exe_path: picked,
        exe_candidates: candidates
            .into_iter()
            .map(|found| ExeCandidate {
                path: found.path.to_string_lossy().to_string(),
                name: found.name,
                size_bytes: found.size,
            })
            .collect(),
        compat: report,
        install: stored.and_then(StoredGame::install_info),
        cover_urls: cover_urls(app_id),
        size_on_disk: size,
        library_path: library,
    }
}

fn record_from_entry(entry: &GameEntry, previous: Option<&StoredGame>) -> StoredGame {
    let mut record = StoredGame {
        id: entry.id.clone(),
        name: entry.name.clone(),
        source: entry.source.clone(),
        app_id: entry.app_id,
        install_dir: entry.install_dir.clone(),
        exe_path: entry.exe_path.clone(),
        size_on_disk: entry.size_on_disk,
        library_path: entry.library_path.clone(),
        ..StoredGame::default()
    };
    if let Some(old) = previous {
        record.dll_name = old.dll_name.clone();
        record.version = old.version.clone();
        record.sha256 = old.sha256.clone();
        record.bink_backup = old.bink_backup.clone();
        record.installed_at = old.installed_at;
        record.previous = old.previous.clone();
        record.streamline = old.streamline;
        record.installed_work_dir = old.installed_work_dir.clone();
    }
    record
}

fn find_record(store: &Store, id: &str) -> Result<StoredGame, String> {
    store
        .games
        .iter()
        .find(|record| record.id == id)
        .cloned()
        .ok_or_else(|| "Unknown game. Run a rescan.".to_string())
}

fn existing_dir(record: &StoredGame) -> Result<PathBuf, String> {
    let dir = PathBuf::from(&record.install_dir);
    if !dir.is_dir() {
        return Err(format!("The folder {} is gone.", dir.display()));
    }
    Ok(dir)
}

fn install_dir_of(record: &StoredGame) -> PathBuf {
    PathBuf::from(&record.install_dir)
}

fn run_parallel<T, R, F>(items: &[T], workers: usize, work: F) -> Vec<R>
where
    T: Sync,
    R: Send,
    F: Fn(&T) -> R + Sync,
{
    if items.is_empty() {
        return Vec::new();
    }
    let workers = workers.clamp(1, items.len());
    let chunk = items.len().div_ceil(workers);
    std::thread::scope(|scope| {
        let handles: Vec<_> = items
            .chunks(chunk)
            .map(|slice| scope.spawn(|| slice.iter().map(&work).collect::<Vec<R>>()))
            .collect();
        handles
            .into_iter()
            .flat_map(|handle| handle.join().unwrap_or_default())
            .collect()
    })
}

fn scan_blocking(
    force: bool,
    progress: &(dyn Fn(ScanProgress) + Sync),
) -> Result<ScanResult, String> {
    let dir = portable::data_dir()?;
    progress(ScanProgress::stage("Checking graphics hardware"));
    let gpu = compat::gpu();
    // The caches answer for a normal scan; a forced one asks the network again.
    progress(ScanProgress::stage("Loading NVIDIA profile list"));
    let nvidia_list = if force {
        nvidia::refresh(&dir).unwrap_or_else(|_| nvidia::load(&dir, true))
    } else {
        nvidia::load(&dir, true)
    };
    let mut store = store::load(&dir);
    let mut errors = Vec::new();
    let mut libraries = Vec::new();
    let mut apps = Vec::new();
    let mut steam_path = None;

    progress(ScanProgress::stage("Reading Steam libraries"));
    match steam::find_steam() {
        Ok(found) => {
            match steam::libraries(&found) {
                Ok(found_libraries) => libraries = found_libraries,
                Err(message) => {
                    errors.push(message);
                    libraries = vec![found.clone()];
                }
            }
            if libraries.is_empty() {
                libraries = vec![found.clone()];
            }
            apps = steam::installed_apps(&libraries);
            steam_path = Some(found.to_string_lossy().to_string());
        }
        Err(message) => errors.push(message),
    }

    let root = steam_path
        .as_deref()
        .map(normalize_path)
        .unwrap_or_default();
    let labels: Vec<SteamLibrary> = libraries
        .iter()
        .map(|path| {
            let text = path.to_string_lossy().to_string();
            let label = if normalize_path(&text) == root {
                "Steam".to_string()
            } else {
                steam::library_label(path)
            };
            SteamLibrary { path: text, label }
        })
        .collect();

    // A folder the user added and then moved away should leave the list with it.
    let manual_records: Vec<StoredGame> = store
        .games
        .iter()
        .filter(|record| record.source == "manual" && Path::new(&record.install_dir).is_dir())
        .cloned()
        .collect();
    let signature = crate::scan_cache::signature(&apps, &store, &gpu, &nvidia_list);
    if !force {
        if let Some(cached) = crate::scan_cache::load(&dir) {
            let fresh = release::unix_now().saturating_sub(cached.saved_at)
                <= SCAN_CACHE_TTL_SECONDS;
            if fresh && cached.signature == signature {
                let mut result = cached.result;
                crate::scan_cache::overlay_installs(&mut result, &store);
                result.scan.steam_path = steam_path;
                result.scan.libraries = labels;
                result.scan.errors = errors;
                result.gpu = gpu;
                result.nvidia_fetched_at = nvidia_list.fetched_at;
                progress(ScanProgress::counted("Library is up to date", 1, 1));
                return Ok(result);
            }
        }
    }

    let jobs: Vec<(steam::SteamApp, Option<StoredGame>)> = apps
        .iter()
        .map(|steam_app| {
            let previous = store
                .games
                .iter()
                .find(|record| {
                    normalize_path(&record.install_dir)
                        == normalize_path(&steam_app.install_dir.to_string_lossy())
                })
                .cloned();
            (steam_app.clone(), previous)
        })
        .collect();

    let total_units = jobs.len() + manual_records.len() + 2;
    let inspected = AtomicUsize::new(0);
    progress(ScanProgress::counted("Inspecting installed games", 0, total_units));
    let mut steam_entries = run_parallel(&jobs, WORKERS, |(steam_app, previous)| {
        let library = libraries
            .iter()
            .filter(|root| steam_app.install_dir.starts_with(root))
            .max_by_key(|root| root.components().count())
            .map(|root| root.to_string_lossy().to_string());
        let entry = make_entry(
            &steam_app.name,
            "steam",
            Some(steam_app.app_id),
            &steam_app.install_dir,
            Some(steam_app.size_on_disk),
            library,
            previous.as_ref(),
            &nvidia_list,
        );
        let done = inspected.fetch_add(1, Ordering::Relaxed) + 1;
        if done == total_units || done % (total_units / 100).max(1) == 0 {
            progress(ScanProgress::counted("Inspecting installed games", done, total_units));
        }
        entry
    });

    // Store art for new titles sits behind a hash directory, so the plain CDN
    // paths miss and only the wide hero art answers. The resolved store header
    // goes first so those games get their cover instead of the background.
    let app_ids: Vec<u32> = steam_entries
        .iter()
        .filter_map(|entry| entry.app_id)
        .collect();
    progress(ScanProgress::counted(
        "Matching cover art",
        inspected.load(Ordering::Relaxed),
        total_units,
    ));
    let cover_catalog = crate::covers::ensure(&dir, &app_ids, true, force);
    for entry in &mut steam_entries {
        let Some(app_id) = entry.app_id else { continue };
        if let Some(url) = cover_catalog.url_for(app_id) {
            entry.cover_urls.insert(0, url.clone());
        }
    }
    inspected.fetch_add(1, Ordering::Relaxed);

    progress(ScanProgress::counted(
        "Inspecting manual game folders",
        inspected.load(Ordering::Relaxed),
        total_units,
    ));
    let manual_entries = run_parallel(&manual_records, WORKERS, |record| {
        let install_dir = PathBuf::from(&record.install_dir);
        let entry = make_entry(
            &record.name,
            "manual",
            None,
            &install_dir,
            record.size_on_disk,
            record.library_path.clone(),
            Some(record),
            &nvidia_list,
        );
        let done = inspected.fetch_add(1, Ordering::Relaxed) + 1;
        if done == total_units || done % (total_units / 100).max(1) == 0 {
            progress(ScanProgress::counted("Inspecting manual game folders", done, total_units));
        }
        entry
    });
    progress(ScanProgress::counted(
        "Saving library",
        inspected.load(Ordering::Relaxed),
        total_units,
    ));

    let mut next = Store {
        cached_release_dir: store.cached_release_dir.clone(),
        cached_release_tag: store.cached_release_tag.clone(),
        games: Vec::new(),
    };
    for entry in &steam_entries {
        let previous = store.games.iter().find(|record| record.id == entry.id);
        next.games.push(record_from_entry(entry, previous));
    }
    for entry in &manual_entries {
        let previous = store.games.iter().find(|record| record.id == entry.id);
        next.games.push(record_from_entry(entry, previous));
    }
    // Keep install metadata for games that dropped out of the Steam scan but are still on disk,
    // otherwise an uninstall would forget which file to remove.
    for record in &store.games {
        let known = next.games.iter().any(|kept| kept.id == record.id);
        let installed = record.dll_name.is_some();
        if !known && installed && Path::new(&record.install_dir).is_dir() {
            next.games.push(record.clone());
        }
    }
    next.games.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));

    store = next;
    if let Err(message) = store::save(&dir, &store) {
        errors.push(message);
    }

    let mut games = steam_entries;
    games.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    let result = ScanResult {
        scan: SteamScan {
            steam_path,
            libraries: labels,
            games,
            errors,
        },
        manual: manual_entries,
        gpu,
        nvidia_fetched_at: nvidia_list.fetched_at,
    };
    // The scan records newly detected executables in the store. Hash that final
    // state, so the next launch's cheap check matches what was just written.
    let final_signature =
        crate::scan_cache::signature(&apps, &store, &result.gpu, &nvidia_list);
    let _ = crate::scan_cache::save(&dir, &final_signature, &result);
    progress(ScanProgress::counted("Library ready", total_units, total_units));
    Ok(result)
}

pub fn scan_all_reporting(
    force: bool,
    progress: impl Fn(ScanProgress) + Sync,
) -> Result<ScanResult, String> {
    with_state_lock(|| scan_blocking(force, &progress))
}

// Used to show the last saved library while the normal scan checks whether it
// still matches. A missing or corrupt cache simply falls back to a normal scan.
pub fn cached_scan() -> Option<ScanResult> {
    let dir = portable::data_dir().ok()?;
    let mut cached = crate::scan_cache::load(&dir)?;
    let store = store::load(&dir);
    crate::scan_cache::overlay_installs(&mut cached.result, &store);
    Some(cached.result)
}

pub fn rescan_game(game_id: String) -> Result<GameEntry, String> {
    let dir = portable::data_dir()?;
    let current = store::load(&dir);
    let record = find_record(&current, &game_id)?;
    let install_dir = existing_dir(&record)?;
    Ok(make_entry(
        &record.name,
        &record.source,
        record.app_id,
        &install_dir,
        record.size_on_disk,
        record.library_path.clone(),
        Some(&record),
        &nvidia::load(&dir, false),
    ))
}

pub fn add_manual_game(path: String) -> Result<GameEntry, String> {
    with_state_lock(|| {
        let install_dir = PathBuf::from(&path);
        if !install_dir.is_dir() {
            return Err("Pick a folder that exists.".to_string());
        }
        let name = folder_name(&install_dir);
        let dir = portable::data_dir()?;
        let entry = make_entry(
            &name,
            "manual",
            None,
            &install_dir,
            None,
            None,
            None,
            &nvidia::load(&dir, false),
        );
        let mut current = store::load(&dir);
        let record = record_from_entry(&entry, None);
        store::upsert(&mut current, record);
        store::save(&dir, &current)?;
        Ok(entry)
    })
}

#[allow(dead_code)]
pub fn forget_game(game_id: String) -> Result<(), String> {
    with_state_lock(|| {
        let dir = portable::data_dir()?;
        let mut current = store::load(&dir);
        if !store::remove(&mut current, &game_id) {
            return Err("Unknown game.".to_string());
        }
        store::save(&dir, &current)
    })
}

pub fn set_game_exe(game_id: String, exe_path: String) -> Result<GameEntry, String> {
    let dir = portable::data_dir()?;
    set_game_exe_at(&dir, game_id, exe_path)
}

fn set_game_exe_at(dir: &Path, game_id: String, exe_path: String) -> Result<GameEntry, String> {
    with_state_lock(|| {
        if !Path::new(&exe_path).is_file() {
            return Err("That executable does not exist.".to_string());
        }
        let mut current = store::load(dir);
        let mut record = find_record(&current, &game_id)?;
        let install_dir = existing_dir(&record)?;
        let chosen = Path::new(&exe_path);
        if !chosen.starts_with(&install_dir) {
            return Err("The executable has to sit inside the game folder.".to_string());
        }
        let same_exe = record
            .exe_path
            .as_deref()
            .is_some_and(|old| normalize_path(old) == normalize_path(&exe_path));
        if !same_exe && record.dll_name.is_some() {
            return Err("Undo the mod install before choosing another executable.".to_string());
        }
        record.exe_path = Some(exe_path);
        store::upsert(&mut current, record.clone());
        store::save(dir, &current)?;
        Ok(make_entry(
            &record.name,
            &record.source,
            record.app_id,
            &install_dir,
            record.size_on_disk,
            record.library_path.clone(),
            Some(&record),
            &nvidia::load(dir, false),
        ))
    })
}

fn install_at(
    dir: &Path,
    game_id: &str,
    dll_name: &str,
    streamline: bool,
) -> Result<InstallInfo, String> {
    let name = dll_name.trim().to_ascii_lowercase();
    let mut current = store::load(dir);
    let mut record = find_record(&current, game_id)?;
    let install_dir = existing_dir(&record)?;
    let selected_work = PathBuf::from(&record.exe_path.clone().unwrap_or_default())
        .parent()
        .filter(|parent| parent.is_dir())
        .map(|parent| parent.to_path_buf())
        .unwrap_or(install_dir);
    let work = match record.installed_work_dir.as_deref().filter(|_| record.dll_name.is_some()) {
        Some(saved) => {
            let path = PathBuf::from(saved);
            if !path.is_dir() {
                return Err(format!(
                    "The folder where MFG Unlocker is installed no longer exists: {}. Nothing was changed.",
                    path.display()
                ));
            }
            path
        }
        None => selected_work,
    };

    if !gamedir::check_folder_writable(&work) {
        return Err(format!(
            "{} cannot be written to without administrator rights. Start the app as administrator, or pick a game folder you own.",
            work.display()
        ));
    }

    let mut info = install::install_with(dir, &work, &name, streamline)?;
    let version = info
        .version
        .clone()
        .or_else(|| release::cached_release(dir).map(|cached| cached.tag));
    // The older build we just replaced belongs to the record being replaced.
    if let Some(previous) = info.previous.as_mut() {
        if previous.version.is_none() {
            previous.version = record.version.clone();
        }
    }
    record.dll_name = Some(info.dll_name.clone());
    record.sha256 = Some(info.sha256.clone());
    record.bink_backup = info.bink_backup.clone();
    record.installed_at = Some(info.installed_at);
    record.version = version.clone();
    record.previous = info.previous.clone();
    record.installed_work_dir = Some(work.to_string_lossy().to_string());
    let streamline_present = work
        .join(STREAMLINE_DIR)
        .join("sl.interposer.dll")
        .is_file();
    record.streamline = info.streamline || (record.streamline && streamline_present);
    info.streamline = record.streamline;
    store::upsert(&mut current, record);
    store::save(dir, &current)?;

    Ok(InstallInfo { version, ..info })
}

fn uninstall_at(dir: &Path, game_id: &str) -> Result<(), String> {
    let mut current = store::load(dir);
    let mut record = find_record(&current, game_id)?;
    let Some(info) = record.install_info() else {
        return Err("Nothing is installed here.".to_string());
    };
    let install_dir = PathBuf::from(&record.install_dir);
    let selected_work = PathBuf::from(&record.exe_path.clone().unwrap_or_default())
        .parent()
        .filter(|parent| parent.is_dir())
        .map(|parent| parent.to_path_buf())
        .unwrap_or(install_dir);
    let work = match record.installed_work_dir.as_deref() {
        Some(saved) => {
            let path = PathBuf::from(saved);
            if !path.is_dir() {
                return Err(format!(
                    "The folder where MFG Unlocker was installed is missing: {}. Nothing was changed.",
                    path.display()
                ));
            }
            path
        }
        None => selected_work,
    };
    if !work.join(&info.dll_name).is_file() {
        return Err(format!(
            "MFG Unlocker's {} was not found in {}. Nothing was changed; the selected executable may no longer point at the folder where the mod was installed.",
            info.dll_name,
            work.display()
        ));
    }
    install::uninstall(&work, &info)?;
    if record.streamline {
        install::remove_streamline(&work);
    }
    match info.previous.clone() {
        // Undo put the older mod build back, so the folder still holds a mod.
        Some(previous) => {
            record.dll_name = Some(info.dll_name.clone());
            record.sha256 = Some(previous.sha256.clone());
            record.version = previous.version.clone();
            record.installed_at = Some(release::unix_now());
            record.bink_backup = info.bink_backup.clone();
            record.previous = None;
            record.streamline = false;
            record.installed_work_dir = Some(work.to_string_lossy().to_string());
        }
        None => {
            record.dll_name = None;
            record.version = None;
            record.sha256 = None;
            record.bink_backup = None;
            record.installed_at = None;
            record.previous = None;
            record.streamline = false;
            record.installed_work_dir = None;
        }
    }
    store::upsert(&mut current, record);
    store::save(dir, &current)
}

pub fn install_mod(game_id: String, dll_name: String, streamline: bool) -> Result<InstallInfo, String> {
    with_state_lock(|| {
        let dir = portable::data_dir()?;
        install_at(&dir, &game_id, &dll_name, streamline)
    })
}

pub fn uninstall_mod(game_id: String) -> Result<(), String> {
    with_state_lock(|| {
        let dir = portable::data_dir()?;
        uninstall_at(&dir, &game_id)
    })
}

#[allow(dead_code)]
pub fn release_info(refresh: bool) -> Result<ReleaseInfo, String> {
    let dir = portable::data_dir()?;
    release::latest_info(&dir, refresh)
}

fn auto_update_at(dir: &Path, refresh: bool) -> AutoUpdateReport {
    let mut report = AutoUpdateReport::default();

    let latest = match release::latest_info(dir, refresh) {
        Ok(latest) => latest,
        Err(message) => {
            report.failed.push(message);
            return report;
        }
    };
    report.release = Some(latest.clone());

    let had_download = release::cached_release(dir).is_none();
    if let Err(message) = release::ensure_dll(dir, false) {
        report.failed.push(message);
        return report;
    }
    report.downloaded = had_download;

    let store = store::load(dir);
    let stale: Vec<(String, String, String)> = store
        .games
        .iter()
        .filter(|record| record.dll_name.is_some())
        .filter(|record| record.version.as_deref() != Some(latest.tag.as_str()))
        .filter_map(|record| {
            let dll = record.dll_name.clone()?;
            Some((record.id.clone(), record.name.clone(), dll))
        })
        .collect();

    for (game_id, name, dll) in stale {
        let from = store
            .games
            .iter()
            .find(|record| record.id == game_id)
            .and_then(|record| record.version.clone());
        match install_at(dir, &game_id, &dll, false) {
            Ok(_) => report.updated.push(UpdatedGame {
                game_id,
                name,
                from,
                to: latest.tag.clone(),
            }),
            // A running game holds the DLL open, so this waits for the next start.
            Err(message) => report.failed.push(format!("{name}: {message}")),
        }
    }

    report
}

pub fn auto_update(refresh: bool) -> Result<AutoUpdateReport, String> {
    with_state_lock(|| {
        let dir = portable::data_dir()?;
        Ok(auto_update_at(&dir, refresh))
    })
}

fn work_dir_in(dir: &Path, game_id: &str) -> Result<PathBuf, String> {
    let current = store::load(dir);
    let record = find_record(&current, game_id)?;
    let install_dir = install_dir_of(&record);
    if record.dll_name.is_some() {
        if let Some(saved) = record.installed_work_dir.as_deref() {
            let path = PathBuf::from(saved);
            if path.is_dir() {
                return Ok(path);
            }
        }
    }
    Ok(exe_dir_of(record.exe_path.as_deref()).unwrap_or(install_dir))
}

// The names the mod can be installed as. Bink names are kept at the end because
// they only apply to a game that ships that DLL.
const PROXY_NAMES: &[&str] = &[
    "version.dll",
    "dinput8.dll",
    "winmm.dll",
    "d3d9.dll",
    "d3d10.dll",
    "d3d11.dll",
    "d3d12.dll",
    "dxgi.dll",
    "dsound.dll",
    "wininet.dll",
    "winhttp.dll",
    "xinput1_1.dll",
    "xinput1_2.dll",
    "xinput1_3.dll",
    "xinput1_4.dll",
    "xinput9_1_0.dll",
    "xinputuap.dll",
    "binkw64.dll",
    "bink2w64.dll",
];

fn bink_backup_of(name: &str) -> Option<String> {
    let lower = name.to_ascii_lowercase();
    let stem = lower.strip_suffix(".dll")?;
    if stem == "binkw64" || stem == "bink2w64" {
        Some(format!("{stem}Hooked.dll"))
    } else {
        None
    }
}

// Only names that can actually be used: a file the game already ships keeps its
// name, and a Bink name is only offered when that DLL is there to be loaded back.
fn proxy_options_at(dir: &Path, game_id: &str) -> Result<Vec<ProxyOption>, String> {
    let current = store::load(dir);
    let record = find_record(&current, game_id)?;
    let work = work_dir_in(dir, game_id)?;
    let installed = record.dll_name.clone();
    let mut options = Vec::new();

    for name in PROXY_NAMES {
        let taken = work.join(name).is_file();
        let state = if installed.as_deref() == Some(*name) {
            "ours"
        } else if let Some(backup) = bink_backup_of(name) {
            let hooked = work.join(backup).is_file();
            if taken && !hooked {
                "bink"
            } else {
                continue;
            }
        } else if taken {
            continue;
        } else {
            "free"
        };
        options.push(ProxyOption {
            name: (*name).to_string(),
            state: state.to_string(),
        });
    }

    // The current install first, then names nothing occupies, then the Bink route.
    options.sort_by_key(|option| match option.state.as_str() {
        "ours" => 0,
        "free" => 1,
        _ => 2,
    });
    Ok(options)
}

pub fn proxy_names(game_id: String) -> Result<Vec<ProxyOption>, String> {
    let dir = portable::data_dir()?;
    proxy_options_at(&dir, &game_id)
}

fn game_work_dir(game_id: &str) -> Result<PathBuf, String> {
    work_dir_in(&portable::data_dir()?, game_id)
}

// V1.8 keeps settings, logs and presets in MFG-Unlocker beside the executable.
// Before its first run that folder does not exist, and the legacy files beside
// the executable are the ones the mod will move on launch.
fn mod_data_dir(work_dir: &Path) -> PathBuf {
    let nested = work_dir.join(MOD_DATA_DIR);
    if nested.is_dir() {
        nested
    } else {
        work_dir.to_path_buf()
    }
}

fn game_mod_data_dir(game_id: &str) -> Result<PathBuf, String> {
    Ok(mod_data_dir(&game_work_dir(game_id)?))
}

pub fn read_settings(game_id: String) -> Result<GameSettings, String> {
    settings::read(&game_mod_data_dir(&game_id)?)
}

pub fn write_settings(game_id: String, settings: GameSettings) -> Result<ApplyResult, String> {
    settings::write(&game_mod_data_dir(&game_id)?, &settings)
}

pub fn read_status(game_id: String) -> Result<Option<StatusSummary>, String> {
    Ok(status::read(&game_mod_data_dir(&game_id)?))
}

pub fn dlss5_presets(game_id: String) -> Result<Vec<dlss5::PresetInfo>, String> {
    dlss5::presets(&game_mod_data_dir(&game_id)?)
}

pub fn dlss5_save_preset(game_id: String, name: String) -> Result<dlss5::PresetInfo, String> {
    dlss5::save_preset(&game_mod_data_dir(&game_id)?, &name)
}

pub fn dlss5_import(game_id: String, text: String) -> Result<dlss5::PresetInfo, String> {
    dlss5::import(&game_mod_data_dir(&game_id)?, &text)
}

pub fn dlss5_delete_preset(game_id: String, name: String) -> Result<(), String> {
    dlss5::delete_preset(&game_mod_data_dir(&game_id)?, &name)
}

pub fn dlss5_export_code(game_id: String) -> Result<String, String> {
    dlss5::export_code(&game_mod_data_dir(&game_id)?)
}

pub fn dlss5_import_from_mods(game_id: String) -> Result<dlss5::ModImportResult, String> {
    let work = game_work_dir(&game_id)?;
    dlss5::import_from_mods(&game_mod_data_dir(&game_id)?, &work)
}

pub fn dlss5_use_preset(game_id: String, name: String) -> Result<dlss5::PresetInfo, String> {
    dlss5::use_preset(&game_mod_data_dir(&game_id)?, &name)
}

pub fn list_logs(game_id: String) -> Result<Vec<LogFile>, String> {
    let work = game_mod_data_dir(&game_id)?;
    let mut logs = Vec::new();
    let Ok(entries) = std::fs::read_dir(&work) else {
        return Ok(logs);
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = path
            .file_name()
            .map(|value| value.to_string_lossy().to_string())
            .unwrap_or_default();
        if !name.starts_with(LOG_PREFIX) || !name.to_ascii_lowercase().ends_with(".log") {
            continue;
        }
        let Ok(meta) = entry.metadata() else { continue };
        let modified = meta
            .modified()
            .ok()
            .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|delta| delta.as_secs())
            .unwrap_or(0);
        logs.push(LogFile {
            path: path.to_string_lossy().to_string(),
            name,
            size_bytes: meta.len(),
            modified,
        });
    }
    logs.sort_by(|a, b| b.modified.cmp(&a.modified));
    Ok(logs)
}

pub fn read_log(path: String, max_bytes: Option<u64>) -> Result<String, String> {
    let limit = max_bytes.unwrap_or(262_144).clamp(4096, 4_194_304) as usize;
    let bytes = std::fs::read(&path).map_err(|error| format!("cannot read the log: {error}"))?;
    let slice = if bytes.len() > limit {
        &bytes[bytes.len() - limit..]
    } else {
        &bytes[..]
    };
    Ok(String::from_utf8_lossy(slice).to_string())
}

pub fn launch_game(game_id: String) -> Result<(), String> {
    let dir = portable::data_dir()?;
    let current = store::load(&dir);
    let record = find_record(&current, &game_id)?;
    let exe = record
        .exe_path
        .clone()
        .map(PathBuf::from)
        .filter(|path| path.is_file())
        .ok_or_else(|| "Pick the game executable first.".to_string())?;
    let mut command = std::process::Command::new(&exe);
    if let Some(parent) = exe.parent() {
        command.current_dir(parent);
    }
    command
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("cannot start {}: {error}", exe.display()))
}

pub fn open_path(path: String) -> Result<(), String> {
    let target = Path::new(&path);
    if !target.exists() {
        return Err("That path does not exist.".to_string());
    }
    std::process::Command::new("explorer.exe")
        .arg(target)
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("cannot open the folder: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{CONTROL_FILE, STATUS_FILE, UI_INI};
    use std::fs;

    fn scratch(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("mfg-commands-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    // A data dir that already holds an extracted release, so nothing touches the network.
    fn seed_release(data: &Path, tag: &str, body: &[u8]) {
        let release_dir = data.join("release");
        let folder = release_dir.join(tag);
        fs::create_dir_all(&folder).unwrap();
        let dll = folder.join(crate::model::MOD_DLL_NAME);
        fs::write(&dll, body).unwrap();
        fs::write(
            folder.join("meta.json"),
            format!(
                "{{\"tag\":\"{tag}\",\"dllSha256\":\"{}\",\"zipSha256\":\"{}\",\"extractedAt\":1000}}",
                release::sha256_file(&dll).unwrap(),
                "0".repeat(64)
            ),
        )
        .unwrap();
        fs::write(
            release_dir.join("latest.json"),
            format!(
                "{{\"tag\":\"{tag}\",\"name\":\"Test release\",\"publishedAt\":\"2026-01-01T00:00:00Z\",\
                 \"assetName\":\"MFGUnlocker-{tag}.zip\",\"sizeBytes\":42,\"sha256\":null,\
                 \"downloadUrl\":\"https://example.invalid/{tag}.zip\",\
                 \"pageUrl\":\"https://example.invalid/{tag}\",\"fetchedAt\":{}}}",
                release::unix_now()
            ),
        )
        .unwrap();
    }

    // The exe sits in a subfolder, the way Unreal games are laid out.
    fn seed_game(data: &Path, game_dir: &Path) -> String {
        let bin = game_dir.join("Binaries");
        fs::create_dir_all(&bin).unwrap();
        let exe = bin.join("Game.exe");
        fs::write(&exe, vec![0u8; 1024]).unwrap();
        let id = game_id_for(game_dir);
        let mut current = store::load(data);
        store::upsert(
            &mut current,
            StoredGame {
                id: id.clone(),
                name: "Test game".into(),
                source: "manual".into(),
                install_dir: game_dir.to_string_lossy().to_string(),
                exe_path: Some(exe.to_string_lossy().to_string()),
                ..StoredGame::default()
            },
        );
        store::save(data, &current).unwrap();
        id
    }

    #[test]
    fn install_update_and_undo_move_through_the_store() {
        let root = scratch("install");
        let data = root.join("data");
        let game_dir = root.join("game");
        fs::create_dir_all(&data).unwrap();
        seed_release(&data, "v1.0.0", b"MZ first build RTXMFG\n");
        let id = seed_game(&data, &game_dir);

        let work = work_dir_in(&data, &id).unwrap();
        assert_eq!(work, game_dir.join("Binaries"));

        let info = install_at(&data, &id, "WINMM.DLL", false).unwrap();
        assert_eq!(info.dll_name, "winmm.dll");
        assert!(work.join("winmm.dll").is_file());
        assert_eq!(
            find_record(&store::load(&data), &id).unwrap().version.as_deref(),
            Some("v1.0.0")
        );

        seed_release(&data, "v2.0.0", b"MZ second build RTXMFG\n");
        let update = install_at(&data, &id, "winmm.dll", false).unwrap();
        assert_eq!(update.version.as_deref(), Some("v2.0.0"));
        assert!(update.previous.is_some());
        assert_eq!(
            find_record(&store::load(&data), &id).unwrap().version.as_deref(),
            Some("v2.0.0")
        );

        uninstall_at(&data, &id).unwrap();
        assert_eq!(
            fs::read(work.join("winmm.dll")).unwrap(),
            b"MZ first build RTXMFG\n".to_vec()
        );
        assert_eq!(
            find_record(&store::load(&data), &id).unwrap().version.as_deref(),
            Some("v1.0.0")
        );

        // undoing the restored build takes the mod out for good
        uninstall_at(&data, &id).unwrap();
        assert!(!work.join("winmm.dll").exists());
        assert!(find_record(&store::load(&data), &id).unwrap().dll_name.is_none());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn an_older_install_is_updated_to_the_newest_release() {
        let root = scratch("autoupdate");
        let data = root.join("data");
        let game_dir = root.join("game");
        fs::create_dir_all(&data).unwrap();
        seed_release(&data, "v2.0.0", b"MZ newest build RTXMFG\n");
        let id = seed_game(&data, &game_dir);
        let work = work_dir_in(&data, &id).unwrap();

        // an install left over from the previous release
        fs::write(work.join("winmm.dll"), b"MZ older build RTXMFG\n").unwrap();
        let mut current = store::load(&data);
        let mut record = find_record(&current, &id).unwrap();
        record.dll_name = Some("winmm.dll".into());
        record.version = Some("v1.0.0".into());
        record.sha256 = Some(release::sha256_file(&work.join("winmm.dll")).unwrap());
        record.installed_at = Some(1);
        record.previous = None;
        record.streamline = true;
        fs::create_dir_all(work.join(STREAMLINE_DIR)).unwrap();
        fs::write(work.join(STREAMLINE_DIR).join("sl.interposer.dll"), b"runtime").unwrap();
        store::upsert(&mut current, record);
        store::save(&data, &current).unwrap();

        let report = auto_update_at(&data, false);
        assert!(report.failed.is_empty(), "no failures: {:?}", report.failed);
        assert_eq!(report.release.as_ref().map(|release| release.tag.as_str()), Some("v2.0.0"));
        assert!(!report.downloaded, "the release was already cached");
        assert_eq!(report.updated.len(), 1);
        assert_eq!(report.updated[0].game_id, id);
        assert_eq!(report.updated[0].from.as_deref(), Some("v1.0.0"));
        assert_eq!(
            fs::read(work.join("winmm.dll")).unwrap(),
            b"MZ newest build RTXMFG\n".to_vec()
        );
        let record = find_record(&store::load(&data), &id).unwrap();
        assert_eq!(record.version.as_deref(), Some("v2.0.0"));
        assert!(record.previous.is_some(), "the replaced build stays for undo");
        assert!(record.streamline, "updating keeps the managed runtime");
        assert!(work.join(STREAMLINE_DIR).join("sl.interposer.dll").is_file());

        // a second pass finds nothing left to do
        let again = auto_update_at(&data, false);
        assert!(again.updated.is_empty());
        uninstall_at(&data, &id).unwrap();
        assert!(!work.join(STREAMLINE_DIR).exists(), "undo removes the runtime the app installed");
        assert!(!find_record(&store::load(&data), &id).unwrap().streamline);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn proxy_options_only_offer_usable_names() {
        let root = scratch("proxies");
        let data = root.join("data");
        let game_dir = root.join("game");
        fs::create_dir_all(&data).unwrap();
        seed_release(&data, "v1.0.0", b"MZ build RTXMFG\n");
        let id = seed_game(&data, &game_dir);
        let work = work_dir_in(&data, &id).unwrap();

        // the game already ships a version.dll and a Bink DLL
        fs::write(work.join("version.dll"), b"the game's own proxy").unwrap();
        fs::write(work.join("binkw64.dll"), b"the game's bink").unwrap();

        let options = proxy_options_at(&data, &id).unwrap();
        assert!(options.iter().all(|option| option.name != "version.dll"));
        assert!(options.iter().all(|option| option.name != "bink2w64.dll"));
        let bink = options
            .iter()
            .find(|option| option.name == "binkw64.dll")
            .expect("the bink route is offered");
        assert_eq!(bink.state, "bink");
        assert_eq!(options.first().unwrap().name, "dinput8.dll");
        assert!(options.iter().all(|option| option.state != "taken"));

        // once the mod is in, its name comes first and is marked as ours
        install_at(&data, &id, "winmm.dll", false).unwrap();
        let options = proxy_options_at(&data, &id).unwrap();
        assert_eq!(options[0].name, "winmm.dll");
        assert_eq!(options[0].state, "ours");
        assert!(options.iter().all(|option| option.state != "taken"));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn settings_status_and_logs_live_in_the_work_folder() {
        let root = scratch("files");
        let data = root.join("data");
        let game_dir = root.join("game");
        fs::create_dir_all(&data).unwrap();
        let id = seed_game(&data, &game_dir);
        let work = work_dir_in(&data, &id).unwrap();

        let wanted = GameSettings {
            mode: "fixed".into(),
            multiplier: 5,
            dlssg_preset: 3,
            ..GameSettings::default()
        };
        assert!(settings::write(&work, &wanted).unwrap().ok);
        let read_back = settings::read(&work).unwrap();
        assert_eq!(read_back.multiplier, 5);
        assert_eq!(read_back.dlssg_preset, 3);

        fs::write(
            work.join(crate::model::STATUS_FILE),
            "{\"version\":40,\"pid\":1,\"heartbeat\":1,\"safeMaximumMultiplier\":6,\
             \"bridgeReady\":true,\"gameFrameGenerationOn\":true,\"appliedFrameGenerationOn\":true,\
             \"desiredMultiplier\":5,\"appliedMultiplier\":5,\
             \"realFpsMilli\":60000,\"dlssFpsMilli\":300000}",
        )
        .unwrap();
        let summary = status::read(&work).unwrap();
        assert_eq!(summary.applied_multiplier, 5);
        assert_eq!(summary.dlss_fps, 300.0);

        fs::write(work.join("RTXMFG-test-0123.log"), "line one\n").unwrap();
        fs::write(work.join("notes.txt"), "ignore me\n").unwrap();
        let names: Vec<String> = fs::read_dir(&work)
            .unwrap()
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().to_string())
            .filter(|name| name.starts_with(LOG_PREFIX) && name.to_ascii_lowercase().ends_with(".log"))
            .collect();
        assert_eq!(names, vec!["RTXMFG-test-0123.log".to_string()]);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn v18_uses_the_nested_mod_folder_when_present() {
        let root = scratch("nesteddata");
        let data = root.join("data");
        let game_dir = root.join("game");
        fs::create_dir_all(&data).unwrap();
        let id = seed_game(&data, &game_dir);
        let work = work_dir_in(&data, &id).unwrap();
        let nested = work.join(MOD_DATA_DIR);
        fs::create_dir_all(&nested).unwrap();
        assert_eq!(mod_data_dir(&work), nested);
        let old_game = work.join(UI_INI);
        fs::write(&old_game, "[SceneFeed]\nEnabled=0\n").unwrap();
        let wanted = GameSettings { multiplier: 1, scene_feed_dlss: true, ..GameSettings::default() };
        assert!(settings::write(&nested, &wanted).unwrap().ok);
        assert!(nested.join(CONTROL_FILE).is_file());
        assert!(!work.join(CONTROL_FILE).exists(), "the legacy root must not get a shadow copy");
        assert_eq!(settings::read(&mod_data_dir(&work)).unwrap().multiplier, 1);
        assert_eq!(fs::read_to_string(&old_game).unwrap(), "[SceneFeed]\nEnabled=0\n");

        fs::write(
            nested.join(STATUS_FILE),
            format!("{{\"heartbeat\":{},\"pid\":7,\"version\":51,\"dynamicRunningMultiplier\":3,\"dynamicMaxCeiling\":4,\"discoveryEngineName\":\"Unity\",\"discoveryApi\":\"D3D12\"}}", release::unix_now()),
        ).unwrap();
        let status = status::read(&mod_data_dir(&work)).unwrap();
        assert_eq!(status.dynamic_running_multiplier, 3);
        assert_eq!(status.dynamic_max_ceiling, 4);
        assert_eq!(status.discovery_engine_name, "Unity");
        fs::write(nested.join("RTXMFG-game-1234.log"), "new folder log\n").unwrap();
        fs::write(work.join("RTXMFG-old-9999.log"), "legacy log\n").unwrap();
        assert_eq!(mod_data_dir(&work), nested, "the nested folder shadows root logs");
        let saved = dlss5::save_preset(&nested, "Late night").unwrap();
        assert_eq!(saved.name, "Late night");
        assert!(nested.join("RTXMFG-Dlss5Presets.txt").is_file());
        assert_eq!(dlss5::presets(&nested).unwrap().len(), 1);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn changing_executable_while_installed_is_refused_and_undo_follows_the_installed_folder() {
        let root = scratch("exe-switch");
        let data = root.join("data");
        let game_dir = root.join("game");
        fs::create_dir_all(&data).unwrap();
        seed_release(&data, "v1.0.0", b"MZ build RTXMFG\n");
        let id = seed_game(&data, &game_dir);
        let work = work_dir_in(&data, &id).unwrap();
        let original_exe = game_dir.join("Binaries").join("Game.exe");
        let alternate_dir = game_dir.join("Alternate");
        fs::create_dir_all(&alternate_dir).unwrap();
        let alternate_exe = alternate_dir.join("Other.exe");
        fs::write(&alternate_exe, vec![0u8; 1024]).unwrap();

        // Choosing a different executable is still fine before anything is installed.
        let entry = set_game_exe_at(&data, id.clone(), alternate_exe.to_string_lossy().to_string()).unwrap();
        assert_eq!(entry.exe_path.as_deref(), Some(alternate_exe.to_string_lossy().as_ref()));
        set_game_exe_at(&data, id.clone(), original_exe.to_string_lossy().to_string()).unwrap();

        let runtime_source = data.join("release").join("v1.0.0").join(STREAMLINE_DIR);
        fs::create_dir_all(&runtime_source).unwrap();
        fs::write(runtime_source.join("sl.interposer.dll"), b"runtime").unwrap();
        fs::write(runtime_source.join("LICENSE-Streamline.txt"), b"license").unwrap();
        let installed = install_at(&data, &id, "winmm.dll", true).unwrap();
        assert!(installed.streamline);
        let record = find_record(&store::load(&data), &id).unwrap();
        assert_eq!(record.installed_work_dir.as_deref(), Some(work.to_string_lossy().as_ref()));
        assert_eq!(record.exe_path.as_deref(), Some(original_exe.to_string_lossy().as_ref()));

        let error = set_game_exe_at(&data, id.clone(), alternate_exe.to_string_lossy().to_string()).unwrap_err();
        assert!(error.contains("Undo the mod install before choosing another executable."), "{error}");
        let record = find_record(&store::load(&data), &id).unwrap();
        assert_eq!(record.exe_path.as_deref(), Some(original_exe.to_string_lossy().as_ref()));
        assert!(work.join("winmm.dll").is_file());
        assert!(work.join(STREAMLINE_DIR).join("sl.interposer.dll").is_file());

        // A record touched outside this flow may point the selected exe elsewhere.
        // Undo must still use the directory recorded at install time.
        let mut current = store::load(&data);
        let mut record = find_record(&current, &id).unwrap();
        record.exe_path = Some(alternate_exe.to_string_lossy().to_string());
        store::upsert(&mut current, record);
        store::save(&data, &current).unwrap();
        assert_eq!(work_dir_in(&data, &id).unwrap(), work);
        uninstall_at(&data, &id).unwrap();
        assert!(!work.join("winmm.dll").exists());
        assert!(!work.join(STREAMLINE_DIR).exists());
        assert!(!alternate_dir.join("winmm.dll").exists());
        assert!(alternate_exe.is_file());
        let record = find_record(&store::load(&data), &id).unwrap();
        assert!(record.dll_name.is_none());
        assert!(record.installed_work_dir.is_none());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn undo_refuses_to_clear_a_record_when_the_proxy_is_not_in_the_resolved_folder() {
        let root = scratch("wrong-undo-folder");
        let data = root.join("data");
        let game_dir = root.join("game");
        fs::create_dir_all(&data).unwrap();
        seed_release(&data, "v1.0.0", b"MZ build RTXMFG\n");
        let id = seed_game(&data, &game_dir);
        let work = work_dir_in(&data, &id).unwrap();
        install_at(&data, &id, "winmm.dll", false).unwrap();
        let alternate_dir = game_dir.join("Alternate");
        fs::create_dir_all(&alternate_dir).unwrap();
        let alternate_exe = alternate_dir.join("Other.exe");
        fs::write(&alternate_exe, vec![0u8; 1024]).unwrap();
        let mut current = store::load(&data);
        let mut record = find_record(&current, &id).unwrap();
        record.installed_work_dir = None;
        record.exe_path = Some(alternate_exe.to_string_lossy().to_string());
        store::upsert(&mut current, record);
        store::save(&data, &current).unwrap();

        let error = uninstall_at(&data, &id).unwrap_err();
        assert!(error.contains("was not found"), "{error}");
        assert!(work.join("winmm.dll").is_file(), "the real installed proxy is left alone");
        let record = find_record(&store::load(&data), &id).unwrap();
        assert_eq!(record.dll_name.as_deref(), Some("winmm.dll"), "the record is not silently cleared");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn state_mutations_do_not_overlap() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::sync::Arc;
        use std::time::Duration;

        let inside = Arc::new(AtomicUsize::new(0));
        let most = Arc::new(AtomicUsize::new(0));
        let mut threads = Vec::new();
        for _ in 0..2 {
            let inside = Arc::clone(&inside);
            let most = Arc::clone(&most);
            threads.push(std::thread::spawn(move || {
                with_state_lock(|| {
                    let now = inside.fetch_add(1, Ordering::SeqCst) + 1;
                    most.fetch_max(now, Ordering::SeqCst);
                    std::thread::sleep(Duration::from_millis(20));
                    inside.fetch_sub(1, Ordering::SeqCst);
                });
            }));
        }
        for thread in threads {
            thread.join().unwrap();
        }
        assert_eq!(most.load(Ordering::SeqCst), 1);
    }

    #[test]
    #[ignore = "changes one real installed game; run with MFG_LIVE_UNDO_GAME set and a copy of the data folder"]
    fn live_undo_reinstall_round_trip() {
        let game_id = std::env::var("MFG_LIVE_UNDO_GAME").expect("set MFG_LIVE_UNDO_GAME");
        let entry = rescan_game(game_id.clone()).expect("rescan before undo");
        let install = entry.install.clone().expect("game has a mod installed");
        let dll = install.dll_name.clone();
        let work = PathBuf::from(&entry.work_dir);
        assert!(work.join(&dll).is_file());
        let settings_before = fs::read(work.join(crate::model::CONTROL_FILE)).ok();
        let ini_before = fs::read(work.join(crate::model::UI_INI)).ok();

        uninstall_mod(game_id.clone()).expect("undo the install");
        assert!(!work.join(&dll).exists(), "undo left the proxy DLL behind");
        let after_undo = rescan_game(game_id.clone()).expect("rescan after undo");
        assert!(after_undo.install.is_none(), "the store still calls the game modded");

        let installed = install_mod(game_id.clone(), dll.clone(), false).expect("reinstall the same proxy");
        assert_eq!(installed.dll_name, dll);
        let after = rescan_game(game_id).expect("rescan after reinstall");
        assert_eq!(after.install.as_ref().map(|info| info.dll_name.as_str()), Some(dll.as_str()));
        assert!(work.join(&dll).is_file());
        assert_eq!(fs::read(work.join(crate::model::CONTROL_FILE)).ok(), settings_before);
        assert_eq!(fs::read(work.join(crate::model::UI_INI)).ok(), ini_before);
    }
}
