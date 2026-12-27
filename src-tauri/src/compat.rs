use crate::gamedir;
use crate::model::{CompatReport, GpuInfo, STREAMLINE_DIR};
use std::path::Path;
use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_64KEY};
use winreg::RegKey;

const GPU_CLASS: &str = r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}";

#[cfg(test)]
pub fn classify(game_dir: &Path, exe_dir: Option<&Path>) -> CompatReport {
    classify_with_target(game_dir, exe_dir, &gamedir::TargetProbe::default())
}

pub fn classify_with_target(
    game_dir: &Path,
    exe_dir: Option<&Path>,
    target: &gamedir::TargetProbe,
) -> CompatReport {
    let work_dir = exe_dir.unwrap_or(game_dir);
    let probe = gamedir::probe_dlls(work_dir);
    let has_streamline_folder = work_dir
        .join(STREAMLINE_DIR)
        .join("sl.interposer.dll")
        .is_file();
    let mut notes = Vec::new();

    let state = match (probe.frame_gen, probe.streamline) {
        (true, true) => "supported",
        (true, false) => {
            notes.push("Frame generation files are present but no Streamline interposer was found. The mod usually still attaches.".into());
            "likely"
        }
        (false, true) => {
            notes.push("Streamline is present without a DLSS frame generation plug-in. Frame Generation has to come from the game or from an NVIDIA app override.".into());
            "no-frame-gen"
        }
        // DLSS is integrated, just not frame generation, so that is a real answer
        (false, false) if probe.super_res => "no-frame-gen",
        (false, false) => {
            // Replaced below by the scene feed result for this target.
            "unknown"
        }
    };

    let state = if matches!(state, "no-frame-gen" | "unknown") {
        if target.bits == 32 {
            notes.push("The scene feed needs a 64-bit game. This executable is 32-bit.".into());
            "unsupported-32"
        } else if target.bits == 64 && (target.modern_dx() || target.vulkan) {
            let api = if target.dx12 {
                "DirectX 12"
            } else if target.dx11 {
                "DirectX 11"
            } else {
                "Vulkan"
            };
            notes.push(format!(
                "No DLSS Frame Generation files found. MFG Unlocker 1.8.1 can add frame generation through its scene feed in this 64-bit {api} game."
            ));
            if probe.streamline {
                notes.push("This game already ships Streamline for its own DLSS features. It does not need the separate RTXMFG-Streamline folder.".into());
            } else if has_streamline_folder {
                notes.push("The RTXMFG-Streamline runtime is present beside the game executable.".into());
            } else if target.vulkan {
                notes.push("Vulkan games may not load DirectX proxy names. Start with winmm.dll or dinput8.dll. RTX cards need the RTXMFG-Streamline runtime in the selected mod folder.".into());
            } else {
                notes.push("RTX cards need the RTXMFG-Streamline runtime for this route. The app can copy it from the mod download when installing.".into());
            }
            "scene-feed"
        } else if target.bits == 64 && (target.dx9 || target.dx10) {
            notes.push("The scene feed supports 64-bit DirectX 11, DirectX 12 and Vulkan games. This game only showed a DirectX 9 or 10 renderer.".into());
            "unsupported-dx9"
        } else if target.bits == 64 {
            notes.push("This is a 64-bit game. The renderer could not be identified as DirectX 11, DirectX 12 or Vulkan from the executable, but the scene feed is worth trying in those games.".into());
            "scene-candidate"
        } else {
            notes.push("Could not confirm the game is 64-bit. The scene feed supports 64-bit DirectX 11, DirectX 12 and Vulkan games, but not 32-bit or DirectX 9 games.".into());
            "scene-candidate"
        }
    } else {
        state
    };

    if probe.super_res && !probe.frame_gen {
        notes.push("DLSS Super Resolution files found, Frame Generation was not.".into());
    }
    if probe.optiscaler {
        notes.push("OptiScaler is installed here. Install MFG Unlocker as an OptiScaler plug-in (MFGUnlocker.asi) instead of a proxy DLL.".into());
    }
    if probe.vulkan {
        notes.push("A Vulkan runtime file sits beside the executable. Vulkan games may not load DirectX proxy DLL names.".into());
    }

    CompatReport {
        state: state.to_string(),
        has_frame_gen: probe.frame_gen,
        has_streamline: probe.streamline,
        has_super_res: probe.super_res,
        has_vulkan: probe.vulkan || target.vulkan,
        has_opti_scaler: probe.optiscaler,
        has_dlss5: probe.dlss5,
        has_streamline_folder,
        bits: target.bits,
        has_dx11: target.dx11,
        has_dx12: target.dx12,
        has_dx9: target.dx9,
        has_dx10: target.dx10,
        notes,
        nvidia_tier: 0,
        nvidia_name: None,
    }
}

pub fn gpu() -> GpuInfo {
    let names = registry_adapters();
    let chosen = names
        .iter()
        .find(|(name,_)| name.to_ascii_uppercase().contains("NVIDIA"))
        .or_else(|| names.first());

    match chosen {
        Some((name,version)) => {
            let mut gpu = describe_gpu(name);
            gpu.driver = version.as_deref().map(|v| driver_label(name,v));
            gpu
        }
        None => describe_gpu(""),
    }
}

fn describe_gpu(name: &str) -> GpuInfo {
    let upper = name.to_ascii_uppercase();
    let (family, max_multiplier) = if upper.contains("RTX 50") {
        ("blackwell", 6)
    } else if upper.contains("RTX 40") {
        ("ada", 6)
    } else if upper.contains("RTX 30") {
        ("ampere", 6)
    } else if upper.contains("RTX 20") {
        ("turing", 6)
    } else if upper.contains("NVIDIA") {
        ("other", 0)
    } else if name.is_empty() {
        ("unknown", 0)
    } else {
        ("other", 0)
    };

    GpuInfo {
        name: name.to_string(),
        driver: None,
        family: family.to_string(),
        max_multiplier,
    }
}

fn driver_label(name: &str, version: &str) -> String {
    if name.to_ascii_uppercase().contains("NVIDIA") {
        let parts: Vec<_> = version.split('.').collect();
        if parts.len()==4 && parts.iter().all(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())) && parts[3].len()<=4 {
            let suffix=format!("{:0>4}",parts[3]);
            return format!("{}{}.{}",parts[2].chars().last().unwrap(),&suffix[..2],&suffix[2..]);
        }
    }
    version.to_owned()
}

fn registry_adapters() -> Vec<(String,Option<String>)> {
    let mut names = Vec::new();
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let Ok(class) = hklm.open_subkey_with_flags(GPU_CLASS, KEY_READ | KEY_WOW64_64KEY) else {
        return names;
    };

    for index in class.enum_keys().flatten() {
        if index.len() != 4 || !index.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        let Ok(sub) = class.open_subkey_with_flags(&index, KEY_READ | KEY_WOW64_64KEY) else {
            continue;
        };
        let Ok(desc) = sub.get_value::<String, _>("DriverDesc") else {
            continue;
        };
        if desc.trim().is_empty() {
            continue;
        }
        let version=sub.get_value::<String,_>("DriverVersion").ok().filter(|v| !v.is_empty());
        names.push((desc,version));
    }

    names
}

#[cfg(test)]
mod tests {
    use super::{classify, classify_with_target, describe_gpu, STREAMLINE_DIR};

    #[test]
    fn driver_versions_follow_vendor_numbering() {
        assert_eq!(super::driver_label("NVIDIA GeForce", "32.0.16.2101"),"621.01");
        assert_eq!(super::driver_label("NVIDIA", "32.0.16.52"),"600.52");
        assert_eq!(super::driver_label("Intel", "32.0.16.2101"),"32.0.16.2101");
    }

    #[test]
    fn super_resolution_alone_reads_as_no_frame_gen() {
        let root = std::env::temp_dir().join(format!("mfg-classify-{}", std::process::id()));
        let game = root.join("game");
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&game).unwrap();
        std::fs::write(game.join("nvngx_dlss.dll"), b"x").unwrap();

        let report = classify(&game, None);
        assert_eq!(report.state, "scene-candidate");
        assert!(report.has_super_res);
        assert!(!report.has_frame_gen);

        std::fs::remove_file(game.join("nvngx_dlss.dll")).unwrap();
        let report = classify(&game, None);
        assert_eq!(report.state, "scene-candidate");

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn families_follow_the_card_name() {
        assert_eq!(describe_gpu("NVIDIA GeForce RTX 4080").family, "ada");
        assert_eq!(describe_gpu("NVIDIA GeForce RTX 3080 Ti").family, "ampere");
        assert_eq!(describe_gpu("NVIDIA GeForce RTX 2080").family, "turing");
        assert_eq!(describe_gpu("NVIDIA GeForce RTX 5090").family, "blackwell");
        assert_eq!(describe_gpu("AMD Radeon RX 7900 XTX").family, "other");
        assert_eq!(describe_gpu("").family, "unknown");
    }

    #[test]
    fn only_dlss_capable_cards_report_a_multiplier() {
        assert_eq!(describe_gpu("NVIDIA GeForce RTX 4070").max_multiplier, 6);
        assert_eq!(describe_gpu("AMD Radeon RX 7800 XT").max_multiplier, 0);
    }

    #[test]
    fn scene_feed_targets_are_offered_without_dlss_files() {
        let root = std::env::temp_dir().join(format!("mfg-scene-{}", std::process::id()));
        let game = root.join("game");
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&game).unwrap();
        let mut target = crate::gamedir::TargetProbe { bits: 64, dx11: true, ..Default::default() };
        let report = classify_with_target(&game, Some(&game), &target);
        assert_eq!(report.state, "scene-feed");
        assert!(report.has_dx11);
        assert!(!report.has_streamline_folder);
        assert!(report.notes.iter().any(|note| note.contains("MFG Unlocker 1.8.1")));

        std::fs::create_dir_all(game.join(STREAMLINE_DIR)).unwrap();
        std::fs::write(game.join(STREAMLINE_DIR).join("sl.interposer.dll"), b"x").unwrap();
        assert!(classify_with_target(&game, Some(&game), &target).has_streamline_folder);
        std::fs::remove_dir_all(game.join(STREAMLINE_DIR)).unwrap();

        target.bits = 32;
        assert_eq!(classify_with_target(&game, Some(&game), &target).state, "unsupported-32");
        target = crate::gamedir::TargetProbe { bits: 64, vulkan: true, ..Default::default() };
        let vulkan = classify_with_target(&game, Some(&game), &target);
        assert_eq!(vulkan.state, "scene-feed");
        assert!(vulkan.has_vulkan);
        assert!(vulkan.notes.iter().any(|note| note.contains("Vulkan games may not load DirectX proxy names")));
        target.bits = 32;
        assert_eq!(classify_with_target(&game, Some(&game), &target).state, "unsupported-32");
        target = crate::gamedir::TargetProbe { bits: 64, dx12: true, ..Default::default() };
        assert_eq!(classify_with_target(&game, Some(&game), &target).state, "scene-feed");
        let _ = std::fs::remove_dir_all(&root);
    }
}
