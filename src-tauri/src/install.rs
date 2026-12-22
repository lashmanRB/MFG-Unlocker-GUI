use crate::model::{InstallInfo, PreviousInstall, MOD_DLL_NAME, STREAMLINE_DIR};
use crate::release;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

// A mod DLL that a process has mapped cannot be replaced or removed, and Windows
// reports that as a sharing violation. Naming the file and the likely reason beats
// a bare errno in a toast.
fn lock_message(path: &Path) -> String {
    let name = path
        .file_name()
        .map(|value| value.to_string_lossy().to_string())
        .unwrap_or_else(|| path.to_string_lossy().to_string());
    format!("{name} is still in use by another process, most likely the game itself. Close the game and try again.")
}

fn io_message(error: &std::io::Error, path: &Path, what: &str) -> String {
    if error.raw_os_error() == Some(32) {
        lock_message(path)
    } else {
        format!("{what} {}: {error}", path.display())
    }
}

// The DLL has grown with every release (v1.8.1 is about 18 MiB), so leave room
// for that growth. The scan is streamed and stops after this many bytes.
const MARKER_SCAN_LIMIT: u64 = 64 * 1024 * 1024;
const MARKER_CHUNK: usize = 1024 * 1024;
// Below this, two files of nearly the same size say nothing about either of them.
const SIMILAR_SIZE_FLOOR: u64 = 256 * 1024;

#[cfg(test)]
pub fn install(data_dir: &Path, game_dir: &Path, dll_name: &str) -> Result<InstallInfo, String> {
    install_with(data_dir, game_dir, dll_name, false)
}

pub fn install_with(
    data_dir: &Path,
    game_dir: &Path,
    dll_name: &str,
    streamline: bool,
) -> Result<InstallInfo, String> {
    let name = checked_name(dll_name)?;
    if !game_dir.is_dir() {
        return Err(format!("The game folder {} does not exist.", game_dir.display()));
    }

    let cached = release::ensure_dll(data_dir, false)?;

    // A Bink name belongs to the game's own DLL: move that one aside first so the
    // mod's proxy can load it back under the Hooked name.
    let bink_backup = preserve_bink(game_dir, &name)?;

    let target = game_dir.join(&name);
    if target.is_file() && !is_ours(&target, &cached) {
        return Err(format!(
            "{name} is already in the game folder and is not MFG Unlocker. Pick another name."
        ));
    }

    // Updating an older build of the mod keeps it here, so undo can go back to it.
    let previous = stash_previous(data_dir, game_dir, &target, &name, &cached);
    let same_build_present = target.is_file();

    std::fs::copy(&cached.dll_path, &target).map_err(|error| {
        restore_bink(game_dir, &name, bink_backup.as_deref());
        restore_previous(&target, previous.as_ref());
        io_message(&error, &target, "cannot replace")
    })?;

    let sha256 = release::sha256_file(&target)?;
    if !sha256.eq_ignore_ascii_case(&cached.sha256) {
        let _ = std::fs::remove_file(&target);
        restore_bink(game_dir, &name, bink_backup.as_deref());
        restore_previous(&target, previous.as_ref());
        return Err(format!("The copy of {name} did not match the download, so it was removed."));
    }

    let streamline = if streamline && !game_dir.join(STREAMLINE_DIR).exists() {
        match install_streamline(&cached, game_dir) {
            Ok(()) => true,
            Err(error) => {
                let _ = std::fs::remove_file(&target);
                restore_previous(&target, previous.as_ref());
                if previous.is_none() && same_build_present {
                    let _ = std::fs::copy(&cached.dll_path, &target);
                }
                restore_bink(game_dir, &name, bink_backup.as_deref());
                return Err(error);
            }
        }
    } else {
        false
    };

    Ok(InstallInfo {
        dll_name: name,
        version: Some(cached.tag),
        sha256,
        bink_backup,
        installed_at: release::unix_now(),
        previous,
        streamline,
    })
}

fn install_streamline(cached: &release::CachedRelease, game_dir: &Path) -> Result<(), String> {
    let source = cached
        .streamline_dir
        .as_ref()
        .ok_or_else(|| "this mod release does not include the RTXMFG-Streamline runtime; refresh the release and try again".to_string())?;
    let target = game_dir.join(STREAMLINE_DIR);
    let part = game_dir.join(format!("{STREAMLINE_DIR}.gui.part"));
    let _ = std::fs::remove_dir_all(&part);
    std::fs::create_dir_all(&part)
        .map_err(|error| format!("cannot create {}: {error}", part.display()))?;
    let result = (|| -> Result<(), String> {
        for entry in std::fs::read_dir(source)
            .map_err(|error| format!("cannot read {}: {error}", source.display()))?
            .flatten()
        {
            if !entry.path().is_file() {
                continue;
            }
            let name = entry.file_name();
            let from = entry.path();
            let to = part.join(&name);
            std::fs::copy(&from, &to)
                .map_err(|error| format!("cannot copy {}: {error}", from.display()))?;
        }
        let installed = part.join("sl.interposer.dll");
        let expected = cached.streamline_sha256.as_deref().unwrap_or_default();
        let actual = release::sha256_file(&installed)?;
        if !actual.eq_ignore_ascii_case(expected) {
            return Err("the RTXMFG-Streamline copy did not match the verified download, so it was removed.".to_string());
        }
        std::fs::rename(&part, &target)
            .map_err(|error| format!("cannot place {}: {error}", target.display()))?;
        Ok(())
    })();
    if result.is_err() {
        let _ = std::fs::remove_dir_all(&part);
    }
    result
}

pub fn remove_streamline(game_dir: &Path) {
    let target = game_dir.join(STREAMLINE_DIR);
    if target.is_dir() {
        let _ = std::fs::remove_dir_all(target);
    }
}

fn stash_previous(
    data_dir: &Path,
    game_dir: &Path,
    target: &Path,
    name: &str,
    cached: &release::CachedRelease,
) -> Option<PreviousInstall> {
    if !target.is_file() {
        return None;
    }
    let sha256 = release::sha256_file(target).ok()?;
    if sha256.eq_ignore_ascii_case(&cached.sha256) {
        // Same build, nothing worth keeping.
        return None;
    }
    let backup = backup_path(data_dir, game_dir, name);
    if let Some(parent) = backup.parent() {
        std::fs::create_dir_all(parent).ok()?;
    }
    // Copy, not rename: the game usually sits on a different volume than the app data.
    std::fs::copy(target, &backup).ok()?;
    std::fs::remove_file(target).ok()?;
    Some(PreviousInstall {
        version: None,
        sha256,
        path: backup.to_string_lossy().to_string(),
    })
}

fn backup_path(data_dir: &Path, game_dir: &Path, name: &str) -> PathBuf {
    let key = release::sha256_text(&game_dir.to_string_lossy().to_ascii_lowercase());
    data_dir
        .join("backups")
        .join(&key[..16])
        .join(name)
}

fn restore_previous(target: &Path, previous: Option<&PreviousInstall>) {
    let Some(previous) = previous else { return };
    if !target.exists() {
        let _ = std::fs::copy(&previous.path, target);
    }
}

pub fn uninstall(game_dir: &Path, info: &InstallInfo) -> Result<(), String> {
    let target = game_dir.join(&info.dll_name);
    if target.is_file() {
        std::fs::remove_file(&target)
            .map_err(|error| io_message(&error, &target, "cannot remove"))?;
    }

    // Put back the build this install replaced, if there was one.
    let mut restored = false;
    if let Some(previous) = &info.previous {
        let kept = Path::new(&previous.path);
        if kept.is_file() {
            std::fs::copy(kept, &target)
                .map_err(|error| io_message(&error, &target, "cannot restore the older build to"))?;
            let _ = std::fs::remove_file(kept);
            if let Some(folder) = kept.parent() {
                let _ = std::fs::remove_dir(folder);
            }
            restored = true;
        }
    }

    if let Some(backup_name) = &info.bink_backup {
        let backup = game_dir.join(backup_name);
        if backup.is_file() && !restored {
            std::fs::rename(&backup, game_dir.join(&info.dll_name)).map_err(|error| {
                io_message(&error, &backup, "cannot put the game's DLL back from")
            })?;
        }
    }
    Ok(())
}

fn checked_name(name: &str) -> Result<String, String> {
    let name = name.trim();
    let usable = name.to_ascii_lowercase().ends_with(".dll")
        && !name.contains('\\')
        && !name.contains('/')
        && name
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '.' | '_' | '-'));
    if !usable {
        return Err("That file name cannot be used as a proxy DLL.".to_string());
    }
    Ok(name.to_string())
}

fn bink_backup_name(name: &str) -> Option<String> {
    let lower = name.to_ascii_lowercase();
    let stem = lower.strip_suffix(".dll")?;
    if stem != "binkw64" && stem != "bink2w64" {
        return None;
    }
    Some(format!("{stem}Hooked.dll"))
}

fn preserve_bink(game_dir: &Path, name: &str) -> Result<Option<String>, String> {
    let Some(backup_name) = bink_backup_name(name) else {
        return Ok(None);
    };
    let original = game_dir.join(name);
    let backup = game_dir.join(&backup_name);
    if original.is_file() && !backup.exists() {
        std::fs::rename(&original, &backup)
            .map_err(|error| io_message(&error, &original, "cannot rename"))?;
    }
    // Both files present means the game already runs the proxy and keeps its own
    // DLL in the Hooked file.
    Ok(backup.is_file().then_some(backup_name))
}

// A failed install must not leave the game without its Bink DLL.
fn restore_bink(game_dir: &Path, name: &str, backup: Option<&str>) {
    let Some(backup) = backup else { return };
    let original = game_dir.join(name);
    let hooked = game_dir.join(backup);
    if !original.exists() && hooked.is_file() {
        let _ = std::fs::rename(&hooked, &original);
    }
}

fn is_ours(path: &Path, cached: &release::CachedRelease) -> bool {
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default();
    if name.eq_ignore_ascii_case(MOD_DLL_NAME) {
        return true;
    }
    if let Ok(sha256) = release::sha256_file(path) {
        if sha256.eq_ignore_ascii_case(&cached.sha256) {
            return true;
        }
    }
    let size = file_size(path);
    if size >= SIMILAR_SIZE_FLOOR && size.abs_diff(file_size(&cached.dll_path)) <= 64 {
        return true;
    }
    // An older build of the mod keeps its own name inside.
    is_mod_image(path)
}

fn file_size(path: &Path) -> u64 {
    std::fs::metadata(path).map(|meta| meta.len()).unwrap_or(0)
}

// The mod's own DLL carries its product and file names as plain and UTF-16
// strings, which tells it apart from a game file holding the same name.
fn is_mod_image(path: &Path) -> bool {
    if file_size(path) > MARKER_SCAN_LIMIT {
        return false;
    }
    let Ok(mut file) = File::open(path) else {
        return false;
    };
    let mut carry = Vec::new();
    let mut scanned = 0u64;
    loop {
        let mut chunk = vec![0u8; MARKER_CHUNK];
        let read = file.read(&mut chunk).unwrap_or(0);
        if read == 0 {
            return false;
        }
        chunk.truncate(read);
        let mut bytes = std::mem::take(&mut carry);
        bytes.extend_from_slice(&chunk);
        if has_mod_marker(&bytes) {
            return true;
        }
        scanned += read as u64;
        if scanned >= MARKER_SCAN_LIMIT {
            return false;
        }
        // Markers are short UTF-16 strings as well as plain ASCII; keep enough
        // of the previous chunk that one split across a boundary is still found.
        let keep = bytes.len().min(32);
        carry = bytes[bytes.len() - keep..].to_vec();
    }
}

fn has_mod_marker(bytes: &[u8]) -> bool {
    ["MFGUnlocker", "RTXMFG"].iter().any(|marker| {
        let narrow = marker.as_bytes();
        let wide: Vec<u8> = narrow.iter().flat_map(|byte| [*byte, 0]).collect();
        contains(bytes, narrow) || contains(bytes, &wide)
    })
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|window| window == needle)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    const FAKE_DLL: &[u8] = b"MZ fake mod body with RTXMFG-Universal.json inside\n";

    fn scratch(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("mfg-install-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    // A data dir that already holds the release, so nothing touches the network.
    fn data_dir(root: &Path, tag: &str) -> PathBuf {
        let data = root.join("data");
        let release_dir = data.join("release");
        let folder = release_dir.join(tag);
        fs::create_dir_all(&folder).unwrap();
        let dll = folder.join(MOD_DLL_NAME);
        fs::write(&dll, FAKE_DLL).unwrap();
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
        data
    }

    #[test]
    fn installs_then_removes_the_proxy() {
        let root = scratch("plain");
        let data = data_dir(&root, "v9.9.9");
        let game = root.join("game");
        fs::create_dir_all(&game).unwrap();

        let info = install(&data, &game, "version.dll").unwrap();
        assert_eq!(info.dll_name, "version.dll");
        assert_eq!(info.version.as_deref(), Some("v9.9.9"));
        assert_eq!(info.bink_backup, None);
        assert_eq!(fs::read(game.join("version.dll")).unwrap(), FAKE_DLL);
        assert_eq!(info.sha256, release::sha256_file(&game.join("version.dll")).unwrap());
        assert!(info.installed_at > 0);
        assert!(game.join("version.dll").is_file());

        uninstall(&game, &info).unwrap();
        assert!(!game.join("version.dll").exists());
        // Remove twice: a missing file is not an error.
        uninstall(&game, &info).unwrap();
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn installs_the_optional_streamline_runtime_without_touching_existing_files() {
        let root = scratch("streamlineruntime");
        let data = data_dir(&root, "v9.9.9");
        let game = root.join("game");
        fs::create_dir_all(&game).unwrap();
        let source = data.join("release").join("v9.9.9").join(STREAMLINE_DIR);
        fs::create_dir_all(&source).unwrap();
        fs::write(source.join("sl.interposer.dll"), b"MZ NVIDIA interposer").unwrap();
        fs::write(source.join("LICENSE-Streamline.txt"), b"license").unwrap();

        let info = install_with(&data, &game, "version.dll", true).unwrap();
        assert!(info.streamline);
        let target = game.join(STREAMLINE_DIR);
        assert_eq!(fs::read(target.join("sl.interposer.dll")).unwrap(), b"MZ NVIDIA interposer");
        assert!(target.join("LICENSE-Streamline.txt").is_file());

        let existing = data_dir(&root.join("existing"), "v9.9.9");
        let existing_source = existing.join("release").join("v9.9.9").join(STREAMLINE_DIR);
        fs::create_dir_all(&existing_source).unwrap();
        fs::write(existing_source.join("sl.interposer.dll"), b"new bundle").unwrap();
        let existing_game = root.join("existing-game");
        fs::create_dir_all(existing_game.join(STREAMLINE_DIR)).unwrap();
        fs::write(existing_game.join(STREAMLINE_DIR).join("sl.interposer.dll"), b"user's own").unwrap();
        let info = install_with(&existing, &existing_game, "version.dll", true).unwrap();
        assert!(!info.streamline);
        assert_eq!(fs::read(existing_game.join(STREAMLINE_DIR).join("sl.interposer.dll")).unwrap(), b"user's own");
        remove_streamline(&game);
        assert!(!game.join(STREAMLINE_DIR).exists());
        fs::remove_dir_all(&source).unwrap();
        assert!(install_with(&data, &game, "version.dll", true).is_err());
        assert_eq!(fs::read(game.join("version.dll")).unwrap(), FAKE_DLL, "a missing runtime must not remove the working proxy");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_foreign_dll_is_left_alone() {
        let root = scratch("foreign");
        let data = data_dir(&root, "v9.9.9");
        let game = root.join("game");
        fs::create_dir_all(&game).unwrap();
        let other = b"a different proxy DLL, small on purpose".to_vec();
        fs::write(game.join("d3d11.dll"), &other).unwrap();

        let error = install(&data, &game, "d3d11.dll").unwrap_err();
        assert!(error.contains("d3d11.dll"), "message names the file: {error}");
        assert_eq!(fs::read(game.join("d3d11.dll")).unwrap(), other);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn bink_keeps_the_original_and_gives_it_back() {
        let root = scratch("bink");
        let data = data_dir(&root, "v9.9.9");
        let game = root.join("game");
        fs::create_dir_all(&game).unwrap();
        let original = b"the game's own bink DLL";
        fs::write(game.join("binkw64.dll"), original).unwrap();

        let info = install(&data, &game, "binkw64.dll").unwrap();
        assert_eq!(info.bink_backup.as_deref(), Some("binkw64Hooked.dll"));
        assert_eq!(fs::read(game.join("binkw64Hooked.dll")).unwrap(), original);
        assert_eq!(fs::read(game.join("binkw64.dll")).unwrap(), FAKE_DLL);

        uninstall(&game, &info).unwrap();
        assert!(!game.join("binkw64Hooked.dll").exists());
        assert_eq!(fs::read(game.join("binkw64.dll")).unwrap(), original);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn the_same_name_can_be_used_again_for_the_same_build() {
        let root = scratch("again");
        let data = data_dir(&root, "v9.9.9");
        let game = root.join("game");
        fs::create_dir_all(&game).unwrap();

        install(&data, &game, "dxgi.dll").unwrap();
        let info = install(&data, &game, "dxgi.dll").unwrap();
        assert_eq!(info.sha256, release::sha256_file(&game.join("dxgi.dll")).unwrap());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_name_outside_the_folder_is_refused() {
        let root = scratch("name");
        let data = data_dir(&root, "v9.9.9");
        let game = root.join("game");
        fs::create_dir_all(&game).unwrap();

        assert!(install(&data, &game, "../evil.dll").is_err());
        assert!(install(&data, &game, "version.txt").is_err());
        assert!(!root.join("evil.dll").exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_locked_proxy_says_which_file_is_holding_it() {
        use std::os::windows::fs::OpenOptionsExt;

        let root = scratch("locked");
        let data = data_dir(&root, "v9.9.9");
        let game = root.join("game");
        fs::create_dir_all(&game).unwrap();
        let info = install(&data, &game, "winmm.dll").unwrap();

        // an open handle without delete sharing is what a loaded DLL looks like
        let held = fs::OpenOptions::new()
            .read(true)
            .share_mode(0x1)
            .open(game.join("winmm.dll"))
            .unwrap();
        let error = uninstall(&game, &info).unwrap_err();
        assert!(
            error.contains("still in use"),
            "the message explains the lock: {error}"
        );

        drop(held);
        uninstall(&game, &info).unwrap();
        assert!(!game.join("winmm.dll").exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn markers_are_found_in_both_encodings() {
        let root = scratch("marker");
        let narrow = root.join("narrow.dll");
        fs::write(&narrow, FAKE_DLL).unwrap();
        assert!(is_mod_image(&narrow));

        let wide = root.join("wide.dll");
        let mut bytes = vec![0u8; 32];
        bytes.extend("RTXMFG".encode_utf16().flat_map(u16::to_le_bytes));
        fs::write(&wide, bytes).unwrap();
        assert!(is_mod_image(&wide));

        let other = root.join("other.dll");
        fs::write(&other, b"MZ nothing to see here").unwrap();
        assert!(!is_mod_image(&other));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn an_older_mod_build_larger_than_16_mib_is_still_recognized_and_updated() {
        let root = scratch("large-old-build");
        let data = data_dir(&root, "v1.8.1");
        let game = root.join("game");
        fs::create_dir_all(&game).unwrap();

        // v1.8.0 is 18,035,712 bytes and carries its RTXMFG marker around the
        // same offset as the real DLL. It is a renamed proxy, not MFGUnlocker.dll.
        let mut old = vec![0u8; 18_035_712];
        old[5_783_772..5_783_772 + b"RTXMFG".len()].copy_from_slice(b"RTXMFG");
        fs::write(game.join("version.dll"), &old).unwrap();

        let info = install(&data, &game, "version.dll").unwrap();
        assert_eq!(fs::read(game.join("version.dll")).unwrap(), FAKE_DLL);
        let previous = info.previous.as_ref().expect("the replaced build must be kept for undo");
        assert_eq!(fs::metadata(&previous.path).unwrap().len(), old.len() as u64);
        assert_eq!(previous.version, None);

        // Undo still knows the old DLL was a mod build rather than a game file.
        uninstall(&game, &info).unwrap();
        assert_eq!(fs::read(game.join("version.dll")).unwrap(), old);
        let _ = fs::remove_dir_all(&root);
    }

    fn publish_release(data: &Path, tag: &str, body: &[u8]) {
        let release_dir = data.join("release");
        let folder = release_dir.join(tag);
        fs::create_dir_all(&folder).unwrap();
        let dll = folder.join(MOD_DLL_NAME);
        fs::write(&dll, body).unwrap();
        fs::write(
            folder.join("meta.json"),
            format!(
                "{{\"tag\":\"{tag}\",\"dllSha256\":\"{}\",\"zipSha256\":\"{}\",\"extractedAt\":2000}}",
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

    #[test]
    fn undo_puts_the_replaced_build_back() {
        let root = scratch("undo");
        let data = data_dir(&root, "v1.0.0");
        let game = root.join("game");
        fs::create_dir_all(&game).unwrap();

        let first = install(&data, &game, "winmm.dll").unwrap();
        assert!(first.previous.is_none());
        assert_eq!(fs::read(game.join("winmm.dll")).unwrap(), FAKE_DLL);

        // A newer release replaces the build in the cache, so the next install is an update.
        let newer = b"MZ second build, RTXMFG markers included\n";
        publish_release(&data, "v2.0.0", newer);

        let second = install(&data, &game, "winmm.dll").unwrap();
        assert_eq!(second.version.as_deref(), Some("v2.0.0"));
        let previous = second.previous.clone().expect("the replaced build is kept");
        assert!(Path::new(&previous.path).is_file());
        assert_eq!(fs::read(game.join("winmm.dll")).unwrap(), newer);

        uninstall(&game, &second).unwrap();
        assert_eq!(fs::read(game.join("winmm.dll")).unwrap(), FAKE_DLL);
        assert!(!Path::new(&previous.path).exists());
        let _ = fs::remove_dir_all(&root);
    }
}
