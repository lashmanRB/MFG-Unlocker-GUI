use crate::model::{GameEntry, GpuInfo, ScanResult, Store};
use crate::nvidia::Index;
use crate::release::{sha256_text, unix_now};
use crate::steam::SteamApp;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

const CACHE_FILE: &str = "scan-cache.json";
const CACHE_VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CacheFile {
    version: u32,
    saved_at: u64,
    signature: String,
    scan: ScanResult,
}

pub struct CachedScan {
    pub saved_at: u64,
    pub signature: String,
    pub result: ScanResult,
}

fn cache_path(data_dir: &Path) -> PathBuf {
    data_dir.join(CACHE_FILE)
}

pub fn load(data_dir: &Path) -> Option<CachedScan> {
    let text = fs::read_to_string(cache_path(data_dir)).ok()?;
    let cache: CacheFile = serde_json::from_str(&text).ok()?;
    if cache.version != CACHE_VERSION {
        return None;
    }
    Some(CachedScan {
        saved_at: cache.saved_at,
        signature: cache.signature,
        result: cache.scan,
    })
}

pub fn save(data_dir: &Path, signature: &str, result: &ScanResult) -> Result<(), String> {
    let cache = CacheFile {
        version: CACHE_VERSION,
        saved_at: unix_now(),
        signature: signature.to_string(),
        scan: result.clone(),
    };
    let text = serde_json::to_string(&cache).map_err(|error| error.to_string())?;
    fs::create_dir_all(data_dir)
        .map_err(|error| format!("cannot create {}: {error}", data_dir.display()))?;
    let path = cache_path(data_dir);
    let temporary = data_dir.join(format!("{CACHE_FILE}.tmp"));
    fs::write(&temporary, text)
        .map_err(|error| format!("cannot write {}: {error}", temporary.display()))?;
    fs::rename(&temporary, &path).map_err(|error| {
        let _ = fs::remove_file(&temporary);
        format!("cannot write {}: {error}", path.display())
    })
}

fn normalized(path: &Path) -> String {
    path.to_string_lossy()
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_ascii_lowercase()
}

// The expensive part of a scan is opening game folders and probing executables.
// Steam's manifests and the app's own records are cheap to read, so their
// contents identify the list the cached reports belong to. Executable overrides
// and the NVIDIA list are included because both change what was detected.
pub fn signature(
    apps: &[SteamApp],
    store: &Store,
    gpu: &GpuInfo,
    nvidia: &Index,
) -> String {
    let mut app_rows: Vec<String> = apps
        .iter()
        .map(|app| {
            format!(
                "{}\t{}\t{}\t{}",
                app.app_id,
                app.name,
                normalized(&app.install_dir),
                app.size_on_disk
            )
        })
        .collect();
    app_rows.sort();

    let mut records: Vec<&crate::model::StoredGame> = store.games.iter().collect();
    records.sort_by(|a, b| a.id.cmp(&b.id));
    let mut material = format!(
        "gui={};cache={CACHE_VERSION};gpu={};family={};max={};driver={}\n",
        env!("CARGO_PKG_VERSION"),
        gpu.name,
        gpu.family,
        gpu.max_multiplier,
        gpu.driver.as_deref().unwrap_or_default()
    );
    for row in app_rows {
        material.push_str(&row);
        material.push('\n');
    }
    let mut tiers: Vec<(&str, &str, u8)> = nvidia
        .entries
        .iter()
        .map(|entry| (entry.key.as_str(), entry.name.as_str(), entry.tier))
        .collect();
    tiers.sort_unstable();
    for (key, name, tier) in tiers {
        material.push_str(&format!("nvidia\t{key}\t{name}\t{tier}\n"));
    }
    for record in records {
        if record.source=="manual" {
            material.push_str(if Path::new(&record.install_dir).is_dir() {"present\t"} else {"missing\t"});
        }
        material.push_str(&format!(
            "record\t{}\t{}\t{}\t{}\t{},{}",
            record.id,
            record.name,
            record.source,
            normalized(Path::new(&record.install_dir)),
            record.exe_path.as_deref().unwrap_or(""),
            record.streamline
        ));
        material.push('\n');
    }
    sha256_text(&material)
}

pub fn overlay_installs(result: &mut ScanResult, store: &Store) {
    for entries in [&mut result.scan.games, &mut result.manual] {
        overlay(entries, store);
    }
}

fn overlay(entries: &mut [GameEntry], store: &Store) {
    for entry in entries {
        let record = store.games.iter().find(|record| record.id == entry.id);
        entry.install = record.and_then(|r| r.install_info());
        if let Some(record) = record {
            entry.exe_path.clone_from(&record.exe_path);
            let work = record.installed_work_dir.as_deref().filter(|_| entry.install.is_some())
                .or_else(|| record.exe_path.as_deref().and_then(|p| std::path::Path::new(p).parent()?.to_str()));
            entry.work_dir = work.unwrap_or(&record.install_dir).to_owned();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{CompatReport, InstallInfo, SteamLibrary, SteamScan};
    use std::path::PathBuf;

    fn scratch(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("mfg-scan-cache-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    fn result() -> ScanResult {
        ScanResult {
            scan: SteamScan {
                steam_path: Some("C:\\Steam".into()),
                libraries: vec![SteamLibrary { path: "C:\\Steam".into(), label: "Steam".into() }],
                games: vec![GameEntry {
                    id: "game:c:\\games\\one".into(),
                    name: "One".into(),
                    source: "steam".into(),
                    app_id: Some(10),
                    install_dir: "C:\\Games\\One".into(),
                    work_dir: "C:\\Games\\One".into(),
                    exe_path: Some("C:\\Games\\One\\Game.exe".into()),
                    exe_candidates: vec![],
                    compat: CompatReport {
                        state: "scene-feed".into(),
                        has_frame_gen: false,
                        has_streamline: false,
                        has_super_res: false,
                        has_vulkan: false,
                        has_opti_scaler: false,
                        has_dlss5: false,
                        has_streamline_folder: false,
                        bits: 64,
                        has_dx11: true,
                        has_dx12: false,
                        has_dx9: false,
                        has_dx10: false,
                        notes: vec!["detected".into()],
                        nvidia_tier: 0,
                        nvidia_name: None,
                    },
                    install: Some(InstallInfo {
                        dll_name: "version.dll".into(),
                        version: Some("v1.8.0".into()),
                        sha256: "a".repeat(64),
                        bink_backup: None,
                        installed_at: 1,
                        previous: None,
                        streamline: false,
                    }),
                    cover_urls: vec![],
                    size_on_disk: Some(123),
                    library_path: Some("C:\\Steam".into()),
                }],
                errors: vec![],
            },
            manual: vec![],
            gpu: GpuInfo { name: "GPU".into(), family: "ada".into(), max_multiplier: 6, driver: None },
            nvidia_fetched_at: Some(99),
        }
    }

    #[test]
    fn round_trips_and_rejects_an_old_cache_format() {
        let dir = scratch("roundtrip");
        let scan = result();
        save(&dir, "signature", &scan).unwrap();
        let loaded = load(&dir).unwrap();
        assert_eq!(loaded.signature, "signature");
        assert_eq!(loaded.result.scan.games.len(), 1);
        assert_eq!(loaded.result.scan.games[0].compat.state, "scene-feed");
        assert_eq!(loaded.result.scan.games[0].install.as_ref().unwrap().version.as_deref(), Some("v1.8.0"));

        let path = cache_path(&dir);
        let mut text = fs::read_to_string(&path).unwrap();
        text = text.replacen("\"version\":1", "\"version\":0", 1);
        fs::write(&path, text).unwrap();
        assert!(load(&dir).is_none());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_corrupt_cache_is_ignored() {
        let dir = scratch("broken");
        fs::write(cache_path(&dir), "{ not json").unwrap();
        assert!(load(&dir).is_none());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_signature_changes_with_manifests_records_gpu_or_nvidia_list() {
        let apps = vec![SteamApp {
            app_id: 10,
            name: "One".into(),
            install_dir: PathBuf::from("C:/Games/One"),
            size_on_disk: 123,
        }];
        let store = Store::default();
        let gpu = GpuInfo { name: "GPU".into(), family: "ada".into(), max_multiplier: 6, driver: None };
        let mut nvidia = Index {
            entries: vec![crate::nvidia::Entry {
                name: "One".into(),
                key: "one".into(),
                tier: 4,
            }],
            fetched_at: Some(99),
        };
        let base = signature(&apps, &store, &gpu, &nvidia);
        assert_eq!(base, signature(&apps, &store, &gpu, &nvidia));
        let mut updated_entries = nvidia.clone();
        updated_entries.entries[0].tier = 6;
        assert_ne!(base, signature(&apps, &store, &gpu, &updated_entries));
        // A weekly refresh with identical content must not invalidate the cache.
        nvidia.fetched_at = Some(100);
        assert_eq!(base, signature(&apps, &store, &gpu, &nvidia));
        let mut larger = apps.clone();
        larger[0].size_on_disk += 1;
        assert_ne!(base, signature(&larger, &store, &gpu, &nvidia));
        let mut other_gpu = gpu.clone();
        other_gpu.name = "Other GPU".into();
        assert_ne!(base, signature(&apps, &store, &other_gpu, &nvidia));
        let mut with_override = Store::default();
        with_override.games.push(crate::model::StoredGame {
            id: "game:c:\\games\\one".into(),
            source: "steam".into(),
            install_dir: "C:\\Games\\One".into(),
            exe_path: Some("C:\\Games\\One\\Other.exe".into()),
            ..Default::default()
        });
        assert_ne!(base, signature(&apps, &with_override, &gpu, &nvidia));
    }

    #[test]
    fn cached_install_state_is_replaced_by_the_current_store() {
        let dir = scratch("overlay");
        let mut cached = result();
        save(&dir, "sig", &cached).unwrap();
        let mut loaded = load(&dir).unwrap().result;
        assert!(loaded.scan.games[0].install.is_some());
        overlay_installs(&mut loaded, &Store::default());
        assert!(loaded.scan.games[0].install.is_none());
        let _ = fs::remove_dir_all(&dir);
        cached.scan.games.clear();
    }
}
