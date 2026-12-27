use crate::dlss5::PresetInfo;
use crate::appupdate::AppUpdate;
use crate::model::{
    CompatReport, ExeCandidate, GameEntry, GameSettings, GpuInfo, InstallInfo, PreviousInstall,
    ReleaseInfo, ScanResult, StatusSummary, LogFile, SteamLibrary, SteamScan,
};

use super::format::unix_now;
use super::state::{RailFilter, UiState, WorkspaceTab};

fn compat(state: &str) -> CompatReport {
    CompatReport {
        state: state.to_string(),
        has_frame_gen: state == "supported" || state == "likely",
        has_streamline: state == "supported",
        has_super_res: true,
        has_vulkan: false,
        has_opti_scaler: state == "supported",
        has_dlss5: false,
        has_streamline_folder: state == "scene-feed",
        bits: 64,
        has_dx11: state == "scene-feed",
        has_dx12: false,
        has_dx9: false,
        has_dx10: false,
        notes: if state == "supported" {
            vec!["Frame generation files came from the 2.3 patch, DLSS-G 310.9.16 detected".to_string()]
        } else if state == "likely" {
            vec!["NVIDIA lists this title for Frame Generation, so the files may come from the NVIDIA app rather than the game folder.".to_string()]
        } else {
            Vec::new()
        },
        nvidia_tier: 0,
        nvidia_name: None,
    }
}

fn entry(
    name: &str,
    app_id: Option<u32>,
    source: &str,
    folder: &str,
    state: &str,
    install: Option<InstallInfo>,
) -> GameEntry {
    let install_dir = format!("D:\\SteamLibrary\\steamapps\\common\\{folder}");
    let exe = format!("{install_dir}\\bin\\x64\\Game.exe");
    let mut report = compat(state);
    report.nvidia_tier = match app_id {
        Some(1091500) => 6,
        Some(1627720) => 4,
        Some(2246340) => 2,
        _ => 0,
    };
    GameEntry {
        id: format!("game:{}", install_dir.to_lowercase()),
        name: name.to_string(),
        source: source.to_string(),
        app_id,
        install_dir: install_dir.clone(),
        work_dir: format!("{install_dir}\\bin\\x64"),
        exe_path: Some(exe.clone()),
        exe_candidates: vec![
            ExeCandidate {
                path: exe,
                name: "Game.exe".to_string(),
                size_bytes: 84_300_000,
            },
            ExeCandidate {
                path: format!("{install_dir}\\GameLauncher.exe"),
                name: "GameLauncher.exe".to_string(),
                size_bytes: 1_200_000,
            },
        ],
        compat: report,
        install,
        cover_urls: Vec::new(),
        size_on_disk: Some(69_000_000_000),
        library_path: Some("D:\\SteamLibrary".to_string()),
    }
}

fn install() -> InstallInfo {
    InstallInfo {
        dll_name: "winmm.dll".to_string(),
        version: Some("v1.8.1".to_string()),
        sha256: "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef".to_string(),
        bink_backup: None,
        installed_at: unix_now().saturating_sub(24 * 60 * 60),
        previous: Some(PreviousInstall {
            version: Some("v1.7.3".to_string()),
            sha256: "abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789".to_string(),
            path: "D:\\SteamLibrary\\steamapps\\common\\Cyberpunk 2077\\bin\\x64\\winmm.old".to_string(),
        }),
        streamline: false,
    }
}

pub fn sample_scan() -> ScanResult {
    let a = entry("Cyberpunk 2077", Some(1091500), "steam", "Cyberpunk 2077", "supported", Some(install()));
    let b = entry("Lies of P", Some(1627720), "steam", "Lies of P", "supported", None);
    let c = entry("Monster Hunter Wilds", Some(2246340), "steam", "Monster Hunter Wilds", "likely", None);
    let d = entry("Trepang2", None, "manual", "Trepang2", "likely", None);
    ScanResult {
        scan: SteamScan {
            steam_path: Some("C:\\Program Files (x86)\\Steam".to_string()),
            libraries: vec![SteamLibrary {
                path: "D:\\SteamLibrary".to_string(),
                label: "SteamLibrary".to_string(),
            }],
            games: vec![b, c, a],
            errors: Vec::new(),
        },
        manual: vec![d],
        gpu: GpuInfo {
            name: "NVIDIA GeForce RTX 4090".to_string(),
            driver: Some("621.01".into()),
            family: "ada".to_string(),
            max_multiplier: 6,
        },
        nvidia_fetched_at: Some(unix_now().saturating_sub(3 * 24 * 60 * 60)),
    }
}

pub fn sample_release() -> ReleaseInfo {
    ReleaseInfo {
        tag: "v1.8.1".to_string(),
        name: "MFG Unlocker v1.8.1".to_string(),
        published_at: "2026-12-01T12:00:00Z".to_string(),
        asset_name: "MFGUnlocker-v1.8.1.zip".to_string(),
        size_bytes: 24_000_000,
        sha256: None,
        download_url: "https://example.invalid/MFGUnlocker-v1.8.1.zip".to_string(),
        page_url: "https://github.com/dashdogy/MFG-Unlocker/releases/tag/v1.8.1".to_string(),
        cached_version: Some("v1.8.1".to_string()),
        cached_dll_path: Some("data\\release\\v1.8.1\\MFGUnlocker.dll".to_string()),
    }
}

pub fn scene_populated(state: &mut UiState) {
    state.fixture_mode = true;
    state.apply_scan(sample_scan());
    state.release = Some(sample_release());
    state.release_failed = false;
    let id = state.games[0].id.clone();
    state.select_game(&id);
    state.settings.seed(&id, GameSettings { mode:"fixed".into(), multiplier:3, ..GameSettings::default() });
    seed_proxies(state);
}

pub fn scene_large_library(s:&mut UiState) {
    scene_populated(s);
    let sample=s.games[1].clone();
    for i in 1..=632 {
        let mut game=sample.clone();
        game.name=format!("Example game {i}");
        game.id=format!("sample-{i}");
        game.app_id=None;
        game.cover_urls.clear();
        s.games.push(game);
    }
}

pub fn scene_updating(s:&mut UiState) {
    scene_large_library(s);
    s.auto_update_busy=true;
    s.updating_all=true;
    s.update_progress=Some(crate::model::ScanProgress::counted("Updating Cyberpunk 2077",3,12));
}

pub fn scene_notices(s:&mut UiState) {
    scene_populated(s);
    for message in ["Library refresh complete", "Downloaded MFG Unlocker v1.8.2", "Settings applied to Cyberpunk 2077"] {
        s.toast_seq+=1;
        s.toasts.push(super::state::Toast {id:s.toast_seq,message:message.into(),hovered:false,tone:super::state::ToastTone::Ok,
            expires:std::time::SystemTime::now()+std::time::Duration::from_secs(60)});
    }
}

pub fn scene_workbench(state: &mut UiState) {
    scene_populated(state);
    let id=2322010;
    let game=&mut state.games[0];
    game.name="God of War Ragnar\u{00f6}k".into();
    game.app_id=Some(id);
    game.install_dir="F:\\SteamLibrary\\steamapps\\common\\God of War Ragnarok".into();
    game.work_dir=game.install_dir.clone();
    game.exe_path=Some(format!("{}\\GoWR.exe",game.work_dir));
    game.exe_candidates=vec![ExeCandidate{name:"GoWR.exe".into(),path:game.exe_path.clone().unwrap_or_default(),size_bytes:98566144}];
    game.size_on_disk=Some(188871186842);
    game.compat.has_opti_scaler=false;
    game.compat.notes.clear();
    state.settings.drafts.folder=game.work_dir.clone();
    let profile=state.settings.saved.clone().unwrap_or_default();
    super::drafts::restore(&mut state.settings,&game.id,game.work_dir.clone().into(),game.work_dir.clone().into(),profile);
    state.selected_exe=game.exe_path.clone();
    game.compat.has_dx12=true;
    if let Some(record)=&mut game.install { record.version=Some("v1.8.2".into()); }
    if let Some(release)=&mut state.release { release.tag="v1.8.2".into(); }
    state.sessions.runs.insert(game.id.clone(),super::sessions::Run::example());
    let Some(root)=std::env::var_os("MFG_FIXTURE_ART") else {return};
    let root=std::path::PathBuf::from(root);
    let cache=rune::ImageCache::new(std::sync::Arc::new(||{}));
    for game in &state.games {
        if let Some(bytes)=game.app_id.and_then(|id|super::artwork::icon(&root.join(id.to_string()))) {
            let image=cache.load_scaled(bytes,40.0,2.0);
            let _=image.wait();
            state.covers.insert(game.id.clone(),super::state::CoverSlot{ image:Some(image),loading:false,failed:false });
        }
    }
    state.banners.push_front((id,super::artwork::load(Some(&root.join(id.to_string())),id,false)));
}

pub fn scene_launch(state: &mut UiState) {
    scene_failure(state);
    super::management::review_launch(state);
}

pub fn scene_failure(state: &mut UiState) {
    scene_populated(state);
    let game=&mut state.games[0];
    game.name="DiRT Rally 2.0".into();
    game.app_id=Some(690790);
    game.compat=compat("scene-feed");
    game.exe_path=Some("D:\\Games\\DiRT Rally 2.0\\dirtrally2.exe".into());
    let mut run=super::sessions::Run::default();
    let lines=concat!("[01:57:52.012] RTXMFG build=1.8.0\n",
        "[01:57:54.153] SCENEFEED_LIVE bridge not created: step=usage result=0x80070057 (2560x1440 usage=0x430)\n",
        "[01:57:54.153] SCENEFEED_LIVE DirectX 11 bridge refused: seat=dlssg (dlssg) 2560x1440 step=usage\n",
        "[01:59:45.829] SCENEFEED_REPORT fact feed: frames=0 fed=0 (0%)");
    (run.failure,run.elapsed)=super::sessions::analyze(lines);
    run.modified=unix_now().saturating_sub(3600);
    run.log=Some("RTXMFG-dirtrally2.log".into());
    state.sessions.runs.insert(game.id.clone(),run);
}

pub fn scene_filtered(state: &mut UiState) {
    scene_populated(state);
    state.filter = RailFilter::Installed;
    state.tab = WorkspaceTab::Settings;
    let id = state.games[0].id.clone();
    let mut form = GameSettings::default();
    form.has_control_file = true;
    form.has_ini_file = true;
    form.mode = "fixed".to_string();
    form.multiplier = 2;
    form.show_note = true;
    state.settings.seed(&id, form);
}

pub fn scene_quality(state:&mut UiState) {
    scene_workbench(state);
    state.tab=WorkspaceTab::Settings;
    state.settings.editor.select(super::fields::Section::Quality);
    if let Some(form)=state.settings.form.as_mut() {form.dlss_quality=7;}
}

pub fn scene_help(state:&mut UiState) {
    scene_quality(state);
    state.settings.editor.help = Some("dlss-low");
}

pub fn scene_leave_settings(state:&mut UiState) {
    scene_quality(state);
    state.pending_intent=Some(super::state::PendingIntent::Back);
}

pub fn scene_advanced(state:&mut UiState) {
    scene_filtered(state);
    state.settings.editor.select(super::fields::Section::Advanced);
}

pub fn scene_dlss5(state: &mut UiState) {
    scene_filtered(state);
    state.settings.editor.select(super::fields::Section::Look);
    state.games[0].compat.has_dlss5 = true;
    if let Some(form) = &mut state.settings.form {
        form.dlss5 = true;
        form.dlss5_pass_count = 2;
    }
    if let Some(saved) = &mut state.settings.saved {
        saved.dlss5 = true;
        saved.dlss5_pass_count = 2;
    }
    state.settings.sync_buffers();
    state.settings.presets = [("Cinematic",1,0.75),("Crisp outdoor",2,0.5)].into_iter().map(|(name,model,intensity)| {
        let look=GameSettings{dlss5_model:model,dlss5_overall_intensity:intensity,..GameSettings::default()};
        PresetInfo{name:name.to_owned(),code:crate::dlss5::draft_code(&look,name)}
    }).collect();
}

pub fn scene_looks(state:&mut UiState) {
    scene_dlss5(state);
    state.settings.editor.presets=true;
}

pub fn scene_mod_import(state:&mut UiState) {
    scene_looks(state);
    state.panel=Some(super::state::Panel::Look(super::looks::Dialog::Mods));
    state.settings.mod_source.text.replace_text("[RenoDX.DLSS5]\nNRStyle=2\nNRLocalStructure=1.25\n\n[DlssNr]\nEnabled=true\nStyle=1\nWorkingScale=0.75\nPasses=2");
}

pub fn scene_filters(state:&mut UiState) {
    scene_workbench(state);
    state.panel=Some(super::state::Panel::Filters);
}

pub fn scene_preferences(s:&mut UiState) {
    scene_workbench(s);
    super::prefs::open(s);
}

pub fn scene_assessment(s:&mut UiState) {
    scene_workbench(s);
    s.panel=Some(super::state::Panel::Compatibility);
}

pub fn scene_add_game(s:&mut UiState) {
    scene_workbench(s);
    super::discovery::open(s);
    s.discovery.folder=Some(crate::app_core::manual::Folder{root:"D:\\Games\\Test Drive".into(),name:"Test Drive".into(),
        programs:vec!["bin\\TestDrive.exe".into(),"Launcher.exe".into()],selected:"bin\\TestDrive.exe".into()});
    s.discovery.name.replace_text("Test Drive");
    s.discovery.exe.replace_text("bin\\TestDrive.exe");
}

pub fn scene_components(s:&mut UiState) {
    scene_scene_feed(s);
    s.panel=Some(super::state::Panel::Components);
}

pub fn scene_reports(s:&mut UiState) {
    scene_populated(s);
    s.panel=Some(super::state::Panel::Reports);
}

pub fn scene_hardware(s:&mut UiState) {
    scene_workbench(s);
    s.panel=Some(super::state::Panel::Hardware);
}

pub fn scene_controls(s:&mut UiState) {
    scene_preferences(s);
    s.preview.controls=true;
}

pub fn scene_zoom(s:&mut UiState) {
    scene_preferences(s);
    s.set_zoom(1.5);
}

pub fn scene_marking(state:&mut UiState) {
    scene_workbench(state);
    state.compatibility=RailFilter::Supported;
    super::library::select_all(state);
}

pub fn scene_scene_feed(state: &mut UiState) {
    scene_populated(state);
    let index = state
        .games
        .iter()
        .position(|game| game.name == "Monster Hunter Wilds")
        .unwrap_or(2);
    let id = state.games[index].id.clone();
    let compat = &mut state.games[index].compat;
    compat.state = "scene-feed".into();
    compat.has_frame_gen = false;
    compat.has_streamline = false;
    compat.has_super_res = false;
    compat.has_opti_scaler = false;
    compat.has_vulkan = false;
    compat.has_streamline_folder = false;
    compat.bits = 64;
    compat.has_dx12 = true;
    compat.has_dx11 = false;
    compat.notes = vec![
        "No DLSS Frame Generation files found. MFG Unlocker 1.8.1 can add frame generation through its scene feed in this 64-bit DirectX 12 game.".into(),
        "RTX cards need the RTXMFG-Streamline runtime for this route. The app can copy it from the mod download when installing.".into(),
    ];
    compat.nvidia_tier = 0;
    compat.nvidia_name = None;
    state.select_game(&id);
    seed_proxies(state);
    if let Some(first) = state.proxy_options.first_mut() {
        first.state = "free".into();
    }
    state.default_scene_runtime();
}

pub fn scene_ea_wrc(state: &mut UiState) {
    scene_populated(state);
    let root = "F:\\SteamLibrary\\steamapps\\common\\EA SPORTS WRC";
    let bin = format!("{root}\\WRC\\Binaries\\Win64");
    let game = &mut state.games[0];
    game.name = "EA SPORTS\u{2122} WRC".to_string();
    game.app_id = Some(1849250);
    game.install_dir = root.to_string();
    game.work_dir = bin.clone();
    game.install = None;
    game.compat.state = "scene-candidate".into();
    game.compat.has_frame_gen = false;
    game.compat.has_streamline = false;
    game.compat.has_super_res = false;
    game.compat.has_opti_scaler = false;
    game.compat.has_vulkan = false;
    game.compat.has_streamline_folder = false;
    game.compat.bits = 64;
    game.compat.has_dx11 = false;
    game.compat.has_dx12 = false;
    game.compat.has_dx9 = false;
    game.compat.has_dx10 = false;
    game.compat.notes = vec![
        "This is a 64-bit game. The renderer could not be identified as DirectX 11, DirectX 12 or Vulkan from the executable, but the scene feed is worth trying in those games.".into(),
    ];
    game.compat.nvidia_tier = 0;
    game.compat.nvidia_name = None;
    let wrc = format!("{bin}\\WRC.exe");
    game.exe_path = Some(wrc.clone());
    game.exe_candidates = vec![
        ExeCandidate { path: wrc, name: "WRC.exe".into(), size_bytes: 362_109_760 },
        ExeCandidate {
            path: format!("{bin}\\EAAntiCheat.Installer.exe"),
            name: "EAAntiCheat.Installer.exe".into(),
            size_bytes: 129_671_456,
        },
        ExeCandidate {
            path: format!("{root}\\EAAntiCheat\\EAAntiCheat.Installer.exe"),
            name: "EAAntiCheat.Installer.exe".into(),
            size_bytes: 129_671_456,
        },
        ExeCandidate {
            path: format!("{bin}\\EAAntiCheat.GameServiceLauncher.exe"),
            name: "EAAntiCheat.GameServiceLauncher.exe".into(),
            size_bytes: 19_958_000,
        },
    ];
    state.selected_exe = game.exe_path.clone();
    let id = state.games[0].id.clone();
    state.select_game(&id);
}

pub fn scene_scene_feed_settings(state: &mut UiState) {
    scene_scene_feed(state);
    state.settings.editor.select(super::fields::Section::Scene);
    state.tab = WorkspaceTab::Settings;
    let id = state.games[2].id.clone();
    let mut form = GameSettings::default();
    form.has_control_file = true;
    form.has_ini_file = true;
    form.scene_feed_dlss_mode = "quality".into();
    form.scene_feed_mip_bias = "-1.00".into();
    state.settings.seed(&id, form);
}

fn seed_proxies(state: &mut UiState) {
    state.proxy_options = vec![
        crate::model::ProxyOption {
            name: "winmm.dll".to_string(),
            state: "ours".to_string(),
        },
        crate::model::ProxyOption {
            name: "version.dll".to_string(),
            state: "free".to_string(),
        },
        crate::model::ProxyOption {
            name: "dinput8.dll".to_string(),
            state: "free".to_string(),
        },
    ];
    state.proxy_loading = false;
    state.proxy_error = None;
    state.dll_name = "winmm.dll".to_string();
}

pub fn scene_update_available(state: &mut UiState) {
    scene_populated(state);
    let mut release = sample_release();
    release.tag = "v1.8.2".to_string();
    release.name = "MFG Unlocker v1.8.2".to_string();
    state.release = Some(release);
}

pub fn scene_updates(s:&mut UiState) {
    scene_workbench(s);
    s.panel=Some(super::state::Panel::Updates);
    if let Some(release)=&mut s.release {release.cached_version=Some(release.tag.clone());}
    if let Some(record)=&mut s.games[0].install {record.version=Some("v1.8.1".into());}
}

pub fn scene_package_error(s:&mut UiState) {
    scene_updates(s);
    s.updates.package_error=Some("The cached mod DLL does not match the saved checksum. Download the package again.".into());
    s.release_failed=true;
}

pub fn scene_application(s:&mut UiState) {
    scene_app_update(s);
    s.updates.app=s.app_update.take();
    s.panel=Some(super::state::Panel::Application);
}

pub fn scene_scanning(state: &mut UiState) {
    state.phase = super::state::LoadPhase::Loading;
    state.scan = None;
    state.games.clear();
    state.scanning = true;
    state.scan_progress = Some(crate::model::ScanProgress::counted(
        "Inspecting installed games",
        128,
        636,
    ));
}

pub fn scene_refreshing(state: &mut UiState) {
    scene_populated(state);
    state.scanning = true;
    state.scan_progress = Some(crate::model::ScanProgress::counted(
        "Inspecting installed games",
        128,
        636,
    ));
}

pub fn scene_discovery(s:&mut UiState) {
    scene_workbench(s);
    super::sources::open(s);
}

pub fn scene_steam_review(s:&mut UiState) {
    scene_discovery(s);
    let root=std::path::PathBuf::from("F:\\SteamLibrary");
    let apps=s.games.iter().filter_map(|g|Some(crate::steam::SteamApp{app_id:g.app_id?,name:g.name.clone(),
        install_dir:root.join("steamapps").join("common").join(&g.name),size_on_disk:g.size_on_disk.unwrap_or_default()})).collect();
    s.sources.review=Some(crate::steam::source::Review{root,apps,skipped:1});
    s.panel=Some(super::state::Panel::ReviewLibrary);
}

pub fn scene_refresh_progress(s:&mut UiState) {
    scene_refreshing(s);
    s.panel=Some(super::state::Panel::Refreshing);
}

pub fn scene_refresh_error(s:&mut UiState) {
    scene_workbench(s);
    s.sources.error=Some("The Steam library drive is unavailable.".into());
    s.panel=Some(super::state::Panel::ScanResults);
}

pub fn scene_install_progress(s: &mut UiState) {
    scene_switch(s);
    s.install_busy = Some(2);
}

pub fn scene_install_failure(s: &mut UiState) {
    scene_switch(s);
    s.install_error = Some("winmm.dll is still in use by another process, most likely the game itself. Close the game and try again.".into());
}

pub fn scene_installed(s: &mut UiState) {
    scene_workbench(s);
    if let Some(info) = &mut s.games[0].install {info.previous = None;}
    s.install_dialog = super::state::InstallDialogMode::Installed;
}

pub fn scene_install_replace(state: &mut UiState) {
    scene_update_available(state);
    state.install_dialog = super::state::InstallDialogMode::Replace;
}

pub fn scene_restore(state: &mut UiState) {
    scene_workbench(state);
    state.panel = Some(super::state::Panel::Install);
    state.install_dialog = super::state::InstallDialogMode::Restore;
}

pub fn scene_install_undo(state: &mut UiState) {
    scene_populated(state);
    state.install_dialog = super::state::InstallDialogMode::Undo;
}

pub fn scene_manage(s: &mut UiState) {
    scene_workbench(s);
    s.panel = Some(super::state::Panel::Install);
    let game = &mut s.games[0];
    game.compat.has_streamline = true;
    for (name,size) in [("crs-handler.exe",1_153_433),("crs-uploader.exe",834_124)] {
        game.exe_candidates.push(ExeCandidate {name:name.into(),path:format!("{}\\{name}",game.install_dir),size_bytes:size});
    }
}

pub fn scene_switch(s: &mut UiState) {
    scene_populated(s);
    s.panel = Some(super::state::Panel::Executable);
    let game = &mut s.games[0];
    game.install.as_mut().unwrap().streamline = true;
    game.compat.has_streamline_folder = true;
    s.plan.target = Some(format!("{}\\bin\\DX12\\Game_dx12.exe", game.install_dir));
    s.dll_name = "version.dll".into();
    s.install_streamline = false;
    s.request_install();
}

pub fn scene_programs(s: &mut UiState) {
    scene_manage(s);
    s.panel = Some(super::state::Panel::Executable);
}

pub fn scene_files(s: &mut UiState) {
    scene_manage(s);
    s.panel = Some(super::state::Panel::Files);
}

pub fn scene_proxy_menu(state: &mut UiState) {
    scene_populated(state);
    state.panel=Some(super::state::Panel::Install);
    state.picker = Some(super::view::proxy_menu(state));
}

pub(super) fn sample_status() -> StatusSummary {
    StatusSummary {
        reported: None,
        heartbeat: unix_now(),
        age_seconds: 12,
        pid: 4242,
        protocol_version: 41,
        gpu_family: 1,
        graphics_api: 1,
        bridge_ready: true,
        game_frame_generation_on: true,
        applied_frame_generation_on: true,
        desired_multiplier: 4,
        applied_multiplier: 4,
        dynamic_mode: false,
        safe_maximum_multiplier: 6,
        nvidia_profile_name: "MFG Unlocker - Cyberpunk 2077".to_string(),
        nvidia_tier: 6,
        real_fps: 86.4,
        dlss_fps: 259.2,
        last_set_options_result: 0,
        patch_route: "DLSS-G override".to_string(),
        latency_available: true,
        latency_state: 2,
        latency_mean_us: 14_200,
        latency_p99_us: 21_000,
        latency_real_us: 8_900,
        latency_game_us: 5_300,
        latency_fg_us: 4_200,
        latency_display_us: 3_100,
        latency_age_ms: 750,
        dynamic_running_multiplier: 0,
        dynamic_max_multiplier: 0,
        dynamic_max_ceiling: 0,
        dynamic_max_restart_required: false,
        dlss5_other_mod: 0,
        discovery_engine_name: "REDengine".into(),
        discovery_api: "DirectX 12".into(),
        discovery_feed: String::new(),
        xess_active: false,
        xess_applied: 0,
        xess_status: String::new(),
    }
}

pub fn scene_diagnostics(state: &mut UiState) {
    scene_populated(state);
    state.tab = WorkspaceTab::Diagnostics;
    state.diag.page=super::diagnostics_state::Page::Live;
    let id = state.games[0].id.clone();
    state.diag.active = true;
    state.diag.game_id = Some(id.clone());
    state.diag.pending = true;
    for (i,rate) in [71.0,73.0,70.0,72.0,81.0,83.0,82.0,75.0,66.0,69.0,72.0,80.0,79.0,84.0,86.4].into_iter().enumerate() {
        let mut sample = sample_status();
        sample.heartbeat -= (14-i as u64)*2;
        sample.real_fps = rate;
        sample.dlss_fps = rate*3.0;
        state.diag.observe(sample);
    }
    state.diag.status_loading = false;
    state.diag.files = vec![
        LogFile {
            path: "D:\\SteamLibrary\\steamapps\\common\\Cyberpunk 2077\\bin\\x64\\RTXMFG-Universal.log".to_string(),
            name: "RTXMFG-Universal.log".to_string(),
            size_bytes: 48_320,
            modified: unix_now().saturating_sub(45),
        },
        LogFile {
            path: "D:\\SteamLibrary\\steamapps\\common\\Cyberpunk 2077\\bin\\x64\\RTXMFG-latency.csv".to_string(),
            name: "RTXMFG-latency.csv".to_string(),
            size_bytes: 1_204_112,
            modified: unix_now().saturating_sub(3_900),
        },
    ];
    state.diag.selected_log = Some(state.diag.files[0].path.clone());
    state.diag.log_text = "[MFG] v1.8.1 loaded, protocol 41\n[MFG] hook stage: present\n[MFG] requested multiplier 4x, applied 4x\n[MFG] NVIDIA profile: MFG Unlocker - Cyberpunk 2077\n[MFG] frame generation active, target 165 fps\n".to_string();
}

pub fn scene_latency(s:&mut UiState) {
    scene_diagnostics(s);
    s.diag.page=super::diagnostics_state::Page::Latency;
}

pub fn scene_runtime(s:&mut UiState) {
    scene_diagnostics(s);
    s.diag.page=super::diagnostics_state::Page::Runtime;
}

pub fn scene_details(s:&mut UiState) {
    scene_run(s);
    s.diag.page=super::diagnostics_state::Page::Details;
}

pub fn scene_run(state:&mut UiState) {
    scene_workbench(state);
    state.tab=WorkspaceTab::Diagnostics;
}

pub fn scene_bulk_install(state: &mut UiState) {
    scene_populated(state);
    let ids = vec![state.games[1].id.clone(), state.games[2].id.clone()];
    super::bulk_state::begin_install(state, ids);
    if let Some(bulk) = &mut state.bulk {
        bulk.phase = super::bulk_state::BulkPhase::Names;
        for (index, row) in bulk.rows.iter_mut().enumerate() {
            row.names = vec![
                crate::model::ProxyOption { name: "winmm.dll".to_string(), state: "free".to_string() },
                crate::model::ProxyOption { name: "version.dll".to_string(), state: "free".to_string() },
                crate::model::ProxyOption { name: "dinput8.dll".to_string(), state: "free".to_string() },
            ];
            row.choice = if index == 0 { "winmm.dll".to_string() } else { "version.dll".to_string() };
        }
    }
}

pub fn scene_bulk_results(s: &mut UiState) {
    use super::bulk_state::{self,BulkPhase,RowStatus};
    scene_populated(s);
    s.games[3].exe_path=None;
    let ids=s.games.iter().skip(1).map(|g|g.id.clone()).collect();
    bulk_state::begin_install(s,ids);
    if let Some(b)=&mut s.bulk {
        b.phase=BulkPhase::Done;
        b.rows[0].status=RowStatus::Ok;
        b.rows[1].status=RowStatus::Failed;
        b.rows[1].message=Some("The proxy is in use. Close the game and retry.".into());
        s.games[1].install=Some(InstallInfo{dll_name:b.rows[0].choice.clone(),previous:None,..install()});
    }
}

pub fn scene_bulk_progress(s: &mut UiState) {
    scene_bulk_install(s);
    if let Some(b)=&mut s.bulk {
        b.phase=super::bulk_state::BulkPhase::Running;
        b.rows[0].status=super::bulk_state::RowStatus::Ok;
        b.rows[1].status=super::bulk_state::RowStatus::Running;
    }
}

pub fn scene_bulk_uninstall(state: &mut UiState) {
    scene_populated(state);
    super::bulk_state::begin_uninstall(state, vec![state.games[0].id.clone()]);
}

pub fn scene_app_update(state: &mut UiState) {
    scene_populated(state);
    state.app_update = Some(AppUpdate {
        available: true,
        current: env!("CARGO_PKG_VERSION").into(),
        latest: "2.0.4-demo".into(),
        tag: "v2.0.4-demo".into(),
        name: "MFG Unlocker 2.0.4-demo".into(),
        notes: "## What changed\n- Added Hugeicons across the app.\n- Windows remember where you left them.\n- Fixed a crash when a game folder disappears.\n".to_string(),
        published_at: "2026-12-16T10:00:00Z".to_string(),
        asset_name: "MFG-Unlocker_2.0.4-demo_x64.exe".into(),
        size_bytes: 38_000_000,
        sha256: None,
        download_url: "https://example.invalid/app.exe".to_string(),
        page_url: "https://example.invalid/release".to_string(),
    });
}

fn sample_wizard(state: &mut UiState, step: super::wizard_state::WizardStep) {
    scene_filtered(state);
    super::wizard_state::open(state);
    super::wizard_state::go(state,step);
}

pub fn scene_wizard(state: &mut UiState) {
    sample_wizard(state, super::wizard_state::WizardStep::Mode);
}

pub fn scene_wizard_summary(state: &mut UiState) {
    sample_wizard(state, super::wizard_state::WizardStep::Summary);
}

pub fn scene_compact(state: &mut UiState) {
    scene_populated(state);
    state.zoom = 1.75;
}

pub fn scene_compact_settings(state: &mut UiState) {
    scene_filtered(state);
    state.zoom = 1.75;
}

pub fn scene_compact_wizard(state: &mut UiState) {
    sample_wizard(state, super::wizard_state::WizardStep::Mode);
    state.zoom = 1.75;
}
