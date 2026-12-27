use crate::model::{ApplyResult, GameSettings, CONTROL_FILE, UI_INI};
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};
pub(crate) mod advanced;
pub(crate) mod import;
use advanced::HAIR_INI;

// The version the mod writes into its own control file; the parser ignores it.
const CONTROL_VERSION: u32 = 13;

// The mod reads and writes at most this many bytes and silently falls back to
// defaults past it, so an oversized save must never reach the game folder.
const CONTROL_MAX_BYTES: usize = 4096;

// The mod's [Keybinds] actions, in its menu order.
const KEYBIND_ACTIONS: [&str; 15] = [
    "RaiseMultiplier",
    "LowerMultiplier",
    "Dynamic",
    "FollowGame",
    "Off",
    "Mode2x",
    "Mode3x",
    "Mode4x",
    "Mode5x",
    "Mode6x",
    "FpsReadout",
    "PinPanel",
    "DlssPresetNext",
    "DlssPresetPrevious",
    "DlssPresetDefault",
];

pub fn read(game_dir: &Path) -> Result<GameSettings, String> {
    let control_path = game_dir.join(CONTROL_FILE);
    let ini_path = game_dir.join(UI_INI);

    let mut settings = GameSettings::default();
    settings.has_control_file = control_path.is_file();
    settings.has_ini_file = ini_path.is_file();

    if settings.has_control_file {
        let text = std::fs::read_to_string(&control_path)
            .map_err(|error| format!("cannot read {CONTROL_FILE}: {error}"))?;
        let document: Value = serde_json::from_str(&text)
            .map_err(|error| format!("{CONTROL_FILE} is not valid JSON: {error}"))?;
        let object = document
            .as_object()
            .ok_or_else(|| format!("{CONTROL_FILE} does not hold a JSON object"))?;
        read_control(object, &mut settings);
    }

    if settings.has_ini_file {
        let bytes = std::fs::read(&ini_path)
            .map_err(|error| format!("cannot read {UI_INI}: {error}"))?;
        let (text, _) = decode_text(&bytes);
        read_preferences(&text, &mut settings);
    }

    let hair = game_dir.join(HAIR_INI);
    if hair.is_file() {
        let bytes = std::fs::read(hair).map_err(|e|format!("cannot read {HAIR_INI}: {e}"))?;
        advanced::read(&ini_entries(&decode_text(&bytes).0),&mut settings,true);
    }
    Ok(settings)
}

pub fn write(game_dir: &Path, settings: &GameSettings) -> Result<ApplyResult, String> {
    if !game_dir.is_dir() {
        return Err(format!("The game folder {} does not exist.", game_dir.display()));
    }

    advanced::validate(settings)?;
    if ini_values(settings).iter().filter_map(|(_,_,v)|v.as_deref()).any(|v|v.contains(['\r','\n','\0'])) {
        return Err("A setting contains a line break or null character.".into());
    }
    let mut warnings = Vec::new();

    let control_ok = match write_control(game_dir, settings) {
        Ok(warning) => {
            warnings.extend(warning);
            true
        }
        Err(message) => {
            warnings.push(message);
            false
        }
    };

    let mut ok = control_ok;
    if control_ok {
        for name in [UI_INI, HAIR_INI] {
            match merge_preferences(&game_dir.join(name), settings, name==HAIR_INI) {
                Ok(warning) => warnings.extend(warning),
                Err(message) => {
                    warnings.push(format!("{name} was not saved: {message}"));
                    ok=false;
                }
            }
        }
    }
    Ok(ApplyResult {ok,warnings})
}

fn read_control(object: &Map<String, Value>, settings: &mut GameSettings) {
    let follow_game = object.get("followGame").and_then(Value::as_bool);
    let text_mode = object.get("mode").and_then(Value::as_str);
    settings.mode = match (text_mode, follow_game) {
        (Some("dynamic"), _) => "dynamic",
        (Some("fixed"), _) => "fixed",
        // The mod only honours "follow" when followGame is set with it.
        (Some("follow"), Some(false)) => "fixed",
        (Some("follow"), _) => "follow",
        _ => match follow_game {
            Some(true) => "follow",
            _ => "fixed",
        },
    }
    .to_string();

    if let Some(multiplier) = integer(object, "multiplier") {
        if (1..=6).contains(&multiplier) {
            settings.multiplier = multiplier;
        }
    }

    if let Some(target) = integer(object, "dynamicTargetFrameRate") {
        if target <= 1000 {
            settings.dynamic_target_frame_rate = target;
            settings.dynamic_lock_to_refresh_rate = target == 0;
            settings.dynamic_custom_target_frame_rate = if target == 0 { 120 } else { target };
        }
    }
    if let Some(max) = integer(object, "dynamicMaxMultiplier") {
        if (2..=6).contains(&max) {
            settings.dynamic_max_multiplier = max;
        }
    }

    let unsigned = |key:&str| object.get(key).and_then(Value::as_u64).and_then(|n|u32::try_from(n).ok());
    settings.dlss_quality = unsigned("dlssQuality").filter(|v| *v<=7).unwrap_or(0);
    settings.dlss_quality_percent = unsigned("dlssQualityPercent").filter(|v|(30..=100).contains(v)).unwrap_or(67);
    settings.dlss_dynamic_low = unsigned("dlssDynamicLow").filter(|v|(30..=100).contains(v)).unwrap_or(30);
    settings.dlss_dynamic_high = unsigned("dlssDynamicHigh").filter(|v|(30..=100).contains(v)).unwrap_or(66)
        .max(50).max(settings.dlss_dynamic_low);
    if let Some(preset) = integer(object, "dlssgPreset") {
        if preset <= 3 {
            // v1.7.1 migrates a saved B to game/driver unless the marker says
            // the preset was picked on purpose; show what the mod will apply
            let marked = integer(object, "dlssgDefaults").unwrap_or(0) >= 1;
            settings.dlssg_preset = if preset == 2 && !marked { 0 } else { preset };
        }
    }
    if let Some(preset) = integer(object, "dlssSrPreset") {
        settings.dlss_sr_preset = valid_preset(preset, &[0, 10, 11, 12, 13]);
    }
    if let Some(preset) = integer(object, "dlssRrPreset") {
        settings.dlss_rr_preset = valid_preset(preset, &[0, 4, 5, 6]);
    }
    if let Some(mode) = integer(object, "vsyncMode") {
        if mode <= 2 {
            settings.vsync_mode = mode;
        }
    }
    if let Some(limit) = integer(object, "reflexFrameLimitFps") {
        if limit <= 1000 {
            settings.reflex_frame_limit_fps = limit;
        }
    }

    settings.generated_only_debug = flag(object, "generatedOnlyDebug");
    settings.interval_logging = flag(object, "intervalLogging");

    if let Some(value) = object.get("optiScalerUi").and_then(Value::as_str) {
        if matches!(value, "shared" | "rtxmfg" | "optiscaler") {
            settings.opti_scaler_ui = Some(value.to_string());
        }
    }
    settings.xemfg_standalone = flag(object, "xemfgStandalone");
    settings.xemfg_dynamic = flag(object, "xemfgDynamic");
    settings.xemfg_frames = integer(object, "xemfgFrames").unwrap_or(2).clamp(if settings.xemfg_dynamic {2} else {1}, 6);
    settings.xemfg_target_fps = integer(object, "xemfgTargetFps").unwrap_or(0).min(1000);
    settings.xemfg_rounding = integer(object, "xemfgRounding").unwrap_or(1).min(2);
    settings.xemfg_allow1x = !object.contains_key("xemfgAllow1x") || flag(object,"xemfgAllow1x");
    settings.xemfg_target_as_cap = flag(object, "xemfgTargetAsCap");
    settings.xemfg_flip_queue = integer(object, "xemfgFlipQueue").unwrap_or(0).min(2);
    // only 2 means the swap chain takeover; anything else is the automatic route
    settings.xemfg_streamline = match integer(object, "xemfgStreamline") {
        Some(value) if value == 2 => Some(2),
        _ => None,
    };
    settings.xemfg_block_hudless = flag(object, "xemfgBlockHudless");
    settings.latency_pacing = integer(object, "latencyPacing").unwrap_or(0).min(2);
    settings.dlss5 = flag(object, "dlss5");
    settings.dlss5_hook_stage = integer(object, "dlss5HookStage").unwrap_or(0).min(3);
    settings.dlss5_model = integer(object, "dlss5Model").unwrap_or(0).min(2);
    settings.dlss5_overall_intensity = real(object, "dlss5OverallIntensity", 0.0, 1.0, 1.0);
    settings.dlss5_structure_intensity = real(object, "dlss5StructureIntensity", 0.0, 2.0, 1.0);
    settings.dlss5_tone_intensity = real(object, "dlss5ToneIntensity", 0.0, 2.0, 1.0);
    settings.dlss5_character_intensity = real(object, "dlss5CharacterIntensity", -1.0, 2.0, -1.0);
    settings.dlss5_resolution_scale = real(object, "dlss5ResolutionScale", 0.0, 200.0, 100.0);
    settings.dlss5_resolution_scale_auto = flag(object, "dlss5ResolutionScaleAuto");
    settings.dlss5_boost = flag(object, "dlss5Boost");
    settings.dlss5_pass_count = integer(object, "dlss5PassCount").unwrap_or(1).clamp(1, 10);
    settings.dlss5_extra=crate::dlss5::extra_fields(object);
}

fn real(object: &Map<String, Value>, key: &str, min: f32, max: f32, fallback: f32) -> f32 {
    match object.get(key).and_then(Value::as_f64) {
        Some(value) if value.is_finite() => (value as f32).clamp(min, max),
        _ => fallback,
    }
}

fn read_preferences(text: &str, settings: &mut GameSettings) {
    let entries = ini_entries(text);
    advanced::read(&entries,settings,false);
    if let Some(value)=ini_value(&entries,"FromSoftware","FpsUnlock").or_else(||ini_value(&entries,"EldenRing","FpsUnlock")) {
        settings.fps_unlock=read_bool(value).unwrap_or(true);
    }
    let cap=|section|ini_value(&entries,section,"FrameRateLimit").and_then(|v|v.parse::<u32>().ok()).filter(|n|*n!=0);
    if ini_value(&entries,"FromSoftware","FrameRateLimit").is_some() || ini_value(&entries,"EldenRing","FrameRateLimit").is_some() {
        settings.frame_rate_limit=cap("FromSoftware").or_else(||cap("EldenRing")).map_or(0,|n|n.clamp(30,360));
    }

    if let Some(value) = ini_value(&entries, "Overlay", "Language") {
        settings.language = read_language(value);
    }
    if let Some(value) = ini_value(&entries, "Overlay", "ToggleKey") {
        settings.toggle_key = value.to_string();
    }
    if let Some(value) = ini_value(&entries, "Overlay", "PinnedFps") {
        settings.pinned_fps = read_bool(value).unwrap_or(false);
    }
    if let Some(value) = ini_value(&entries, "Overlay", "LayoutScale") {
        settings.layout_scale = value.to_string();
    }
    // An unreadable flip-metering value follows the mod's default, which is the
    // same state as the key not being set at all.
    if let Some(value) = ini_value(&entries, "Compatibility", "Rtx30FlipMetering") {
        settings.rtx30_flip_metering = read_bool(value);
    }
    if let Some(value) = ini_value(&entries, "Compatibility", "GpuNameOverride") {
        settings.gpu_name_override = read_bool(value).unwrap_or(false);
    }
    if let Some(value) = ini_value(&entries, "Diagnostics", "Logging") {
        settings.write_log_file = read_bool(value).unwrap_or(true);
    }
    if let Some(value) = ini_value(&entries, "Overlay", "PinnedLatency") {
        settings.pinned_latency = read_bool(value).unwrap_or(false);
    }
    if let Some(value) = ini_value(&entries, "Overlay", "LatencyMonitor") {
        settings.latency_monitor = read_bool(value).unwrap_or(true);
    }
    if let Some(value) = ini_value(&entries, "Diagnostics", "LatencyProbe") {
        settings.latency_probe = read_bool(value).unwrap_or(false);
    }
    if let Some(value) = ini_value(&entries, "Keybinds", "ShowNote") {
        settings.show_note = read_bool(value).unwrap_or(true);
    }
    for action in KEYBIND_ACTIONS {
        if let Some(value) = ini_value(&entries, "Keybinds", action) {
            settings.keybinds.insert(action.to_string(), value.to_string());
        }
    }

    let scene_bool = |key: &str, fallback: bool| {
        ini_value(&entries, "SceneFeed", key)
            .and_then(read_bool)
            .unwrap_or(fallback)
    };
    settings.scene_feed_enabled = scene_bool("Enabled", settings.scene_feed_enabled);
    settings.scene_feed_bridge_vulkan = scene_bool("BridgeVulkan", settings.scene_feed_bridge_vulkan);
    settings.scene_feed_dlss = scene_bool("Dlss", settings.scene_feed_dlss);
    settings.scene_feed_jitter = scene_bool("Jitter", settings.scene_feed_jitter);
    settings.scene_feed_opti_upscale_only = scene_bool("OptiUpscaleOnly", settings.scene_feed_opti_upscale_only);
    settings.scene_feed_layer_view_hudless = scene_bool("LayerViewHudless", settings.scene_feed_layer_view_hudless);
    settings.scene_feed_game_motion_blur = scene_bool("GameMotionBlur", settings.scene_feed_game_motion_blur);
    settings.scene_feed_game_taa = scene_bool("GameTaa", settings.scene_feed_game_taa);
    settings.scene_feed_game_speed = scene_bool("GameSpeed", settings.scene_feed_game_speed);
    if let Some(value) = ini_value(&entries, "SceneFeed", "DlssMode") {
        settings.scene_feed_dlss_mode = scene_feed_dlss_mode(value);
    }
    if let Some(value) = ini_value(&entries, "SceneFeed", "OptiDlssMode") {
        settings.scene_feed_opti_dlss_mode = scene_feed_mode(value, "auto");
    }
    if let Some(value) = ini_value(&entries, "SceneFeed", "MipBias") {
        settings.scene_feed_mip_bias = scene_mip_bias(value);
    }
    if let Some(value) = ini_value(&entries, "SceneFeed", "LayerView") {
        settings.scene_feed_layer_view = scene_layer_view(value);
    }
    if let Some(value) = ini_value(&entries, "SceneFeed", "LayerViewOpacity") {
        settings.scene_feed_layer_view_opacity = value
            .trim()
            .parse::<u32>()
            .ok()
            .filter(|value| *value > 0)
            .map(|value| value.clamp(10, 100))
            .unwrap_or(100);
    }
}

fn scene_feed_mode(value: &str, game: &str) -> String {
    match value.trim().to_ascii_lowercase().as_str() {
        "dlaa" => "dlaa",
        "quality" => "quality",
        "balanced" => "balanced",
        "performance" => "performance",
        "ultra_performance" | "ultraperformance" => "ultra_performance",
        _ => game,
    }
    .to_string()
}

// v1.8.1 renamed the default "game" choice to DLAA and made Performance the
// default for a profile that has not picked a mode yet.
fn scene_feed_dlss_mode(value: &str) -> String {
    match value.trim().to_ascii_lowercase().as_str() {
        "dynamic" => "dynamic",
        "game" | "dlaa" => "dlaa",
        "quality" => "quality",
        "balanced" => "balanced",
        "performance" => "performance",
        "ultra_performance" | "ultraperformance" => "ultra_performance",
        _ => "performance",
    }
    .to_string()
}

fn scene_mip_bias(value: &str) -> String {
    let value = value.trim().to_ascii_lowercase();
    if matches!(value.as_str(), "auto" | "sharp" | "off") {
        return value;
    }
    if let Ok(number) = value.parse::<f32>() {
        if number.is_finite() {
            return format!("{:.2}", number.clamp(-3.0, 0.0));
        }
    }
    "auto".to_string()
}

fn scene_layer_view(value: &str) -> String {
    match value.trim().to_ascii_lowercase().as_str() {
        "depth" => "depth",
        "motion" | "vectors" => "motion",
        "check" => "check",
        "grid" | "all" => "grid",
        _ => "off",
    }
    .to_string()
}

fn write_control(game_dir: &Path, settings: &GameSettings) -> Result<Option<String>, String> {
    let path = game_dir.join(CONTROL_FILE);
    let text = control_json(existing_control(&path)?, settings);
    if text.len() > CONTROL_MAX_BYTES {
        return Err(format!(
            "the control file would be {} bytes, past the mod's 4096 byte limit, so it was not written",
            text.len()
        ));
    }
    replace_file(&path, text.as_bytes())
}

// The mod keeps keys this app has no business throwing away (xessModel,
// optiScalerUi and whatever a later build adds), so the saved file is edited,
// not replaced. Only the keys below are ours.
fn control_json(mut control: Map<String,Value>, settings: &GameSettings) -> String {
    // Undo must also clear preset slots that were absent before the import.
    for key in crate::dlss5::extra_fields(&control).keys() {control.remove(key);}
    control.extend(crate::dlss5::extra_fields(&settings.dlss5_extra));
    let low=settings.dlss_dynamic_low.clamp(30,100);
    let high=settings.dlss_dynamic_high.clamp(50,100).max(low);
    let (follow_game, mode) = match settings.mode.as_str() {
        "dynamic" => (false, "dynamic"),
        "fixed" => (false, "fixed"),
        _ => (true, "follow"),
    };
    // v1.7.1 migrates a saved preset B back to game/driver unless this marker
    // says the presets were picked on purpose, so keep it set once it is there.
    let defaults = control
        .get("dlssgDefaults")
        .and_then(|value| value.as_u64())
        .filter(|value| *value >= 1)
        .unwrap_or(1);
    let ours = [
        ("followGame", Value::Bool(follow_game)),
        ("mode", Value::String(mode.to_string())),
        ("multiplier", Value::from(settings.multiplier.clamp(1, 6))),
        ("dynamicTargetFrameRate", Value::from(target_frame_rate(settings))),
        (
            "dynamicMaxMultiplier",
            Value::from(match settings.dynamic_max_multiplier {
                2..=6 => settings.dynamic_max_multiplier,
                _ => 0,
            }),
        ),
        ("dlssgPreset", Value::from(settings.dlssg_preset.min(3))),
        ("dlssQuality", Value::from(if settings.dlss_quality<=7 {settings.dlss_quality} else {0})),
        ("dlssQualityPercent", Value::from(settings.dlss_quality_percent.clamp(30,100))),
        ("dlssDynamicLow", Value::from(low)),
        ("dlssDynamicHigh", Value::from(high)),
        ("dlssgDefaults", Value::from(defaults)),
        ("xemfgStandalone", Value::Bool(settings.xemfg_standalone)),
        ("xemfgFrames", Value::from(settings.xemfg_frames.clamp(if settings.xemfg_dynamic {2} else {1}, 6))),
        ("xemfgDynamic", Value::Bool(settings.xemfg_dynamic)),
        ("xemfgTargetFps", Value::from(settings.xemfg_target_fps.min(1000))),
        ("xemfgRounding", Value::from(settings.xemfg_rounding.min(2))),
        ("xemfgAllow1x", Value::Bool(settings.xemfg_allow1x)),
        ("xemfgTargetAsCap", Value::Bool(settings.xemfg_target_as_cap)),
        ("xemfgFlipQueue", Value::from(settings.xemfg_flip_queue.min(2))),
        ("xemfgBlockHudless", Value::Bool(settings.xemfg_block_hudless)),
        ("latencyPacing", Value::from(settings.latency_pacing.min(2))),
        ("dlss5", Value::Bool(settings.dlss5)),
        ("dlss5HookStage", Value::from(settings.dlss5_hook_stage.min(3))),
        ("dlss5Model", Value::from(settings.dlss5_model.min(2))),
        (
            "dlss5OverallIntensity",
            Value::from(settings.dlss5_overall_intensity.clamp(0.0, 1.0)),
        ),
        (
            "dlss5StructureIntensity",
            Value::from(settings.dlss5_structure_intensity.clamp(0.0, 2.0)),
        ),
        (
            "dlss5ToneIntensity",
            Value::from(settings.dlss5_tone_intensity.clamp(0.0, 2.0)),
        ),
        (
            "dlss5CharacterIntensity",
            Value::from(settings.dlss5_character_intensity.clamp(-1.0, 2.0)),
        ),
        (
            "dlss5ResolutionScale",
            Value::from(settings.dlss5_resolution_scale.clamp(0.0, 200.0)),
        ),
        (
            "dlss5ResolutionScaleAuto",
            Value::Bool(settings.dlss5_resolution_scale_auto),
        ),
        ("dlss5Boost", Value::Bool(settings.dlss5_boost)),
        ("dlss5PassCount", Value::from(settings.dlss5_pass_count.clamp(1, 10))),
        (
            "dlssSrPreset",
            Value::from(valid_preset(settings.dlss_sr_preset, &[0, 10, 11, 12, 13])),
        ),
        (
            "dlssRrPreset",
            Value::from(valid_preset(settings.dlss_rr_preset, &[0, 4, 5, 6])),
        ),
        ("vsyncMode", Value::from(settings.vsync_mode.min(2))),
        ("vsyncChosen", Value::from(1)),
        (
            "reflexFrameLimitFps",
            Value::from(settings.reflex_frame_limit_fps.min(1000)),
        ),
        ("generatedOnlyDebug", Value::Bool(settings.generated_only_debug)),
        ("intervalLogging", Value::Bool(settings.interval_logging)),
        ("version", Value::from(CONTROL_VERSION)),
    ];
    for (key, value) in ours {
        control.insert(key.to_string(), value);
    }
    if let Some(value) = settings.opti_scaler_ui.clone() {
        control.insert("optiScalerUi".to_string(), Value::String(value));
    } else {
        control.remove("optiScalerUi");
    }
    if let Some(value) = settings.xemfg_streamline {
        control.insert("xemfgStreamline".to_string(), Value::from(value));
    } else {
        control.remove("xemfgStreamline");
    }

    serialize_control(&Value::Object(control))
}

// Pretty while it fits the mod's 4096 byte budget, compact when it does not.
fn serialize_control(document: &Value) -> String {
    let mut text = serde_json::to_string_pretty(document).unwrap_or_default();
    text.push('\n');
    if text.len() > CONTROL_MAX_BYTES {
        text = serde_json::to_string(document).unwrap_or_default();
        text.push('\n');
    }
    text
}

fn existing_control(path: &Path) -> Result<Map<String, Value>,String> {
    match std::fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e|format!("Cannot merge invalid {CONTROL_FILE}: {e}")),
        Err(e) if e.kind()==std::io::ErrorKind::NotFound => Ok(Map::new()),
        Err(e) => Err(format!("Cannot read {CONTROL_FILE}: {e}")),
    }
}

// The control file has a single number: 0 locks to the display refresh rate.
fn target_frame_rate(settings: &GameSettings) -> u32 {
    if settings.dynamic_lock_to_refresh_rate {
        0
    } else {
        settings.dynamic_custom_target_frame_rate.min(1000)
    }
}

// A missing value removes the key, which is how the UI says "use the mod's
// default" for a setting that has a real unset state.
fn ini_values(settings: &GameSettings) -> Vec<(&'static str, &'static str, Option<String>)> {
    let language = settings.language.trim();
    let language = if language.is_empty() { "auto" } else { language };
    let mut values = vec![("Overlay", "Language", Some(language.to_string()))];

    let toggle = settings.toggle_key.trim();
    values.push((
        "Overlay",
        "ToggleKey",
        (!toggle.is_empty()).then(|| toggle.to_string()),
    ));
    values.push(("Overlay", "PinnedFps", Some(on_off(settings.pinned_fps))));

    let layout = settings.layout_scale.trim();
    values.push((
        "Overlay",
        "LayoutScale",
        (!layout.is_empty()).then(|| layout.to_string()),
    ));

    values.push((
        "Compatibility",
        "Rtx30FlipMetering",
        settings.rtx30_flip_metering.map(on_off),
    ));
    values.push((
        "Compatibility",
        "GpuNameOverride",
        Some(on_off(settings.gpu_name_override)),
    ));
    values.push(("Diagnostics", "Logging", Some(on_off(settings.write_log_file))));
    values.push(("Overlay", "PinnedLatency", Some(on_off(settings.pinned_latency))));
    values.push(("Overlay", "LatencyMonitor", Some(on_off(settings.latency_monitor))));
    values.push(("Diagnostics", "LatencyProbe", Some(on_off(settings.latency_probe))));
    values.push(("Keybinds", "ShowNote", Some(on_off(settings.show_note))));
    for action in KEYBIND_ACTIONS {
        let bound = settings
            .keybinds
            .get(action)
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty());
        values.push(("Keybinds", action, bound));
    }
    values.extend([
        ("SceneFeed", "Enabled", Some(on_off(settings.scene_feed_enabled))),
        ("SceneFeed", "BridgeVulkan", Some(on_off(settings.scene_feed_bridge_vulkan))),
        ("SceneFeed", "Dlss", Some(on_off(settings.scene_feed_dlss))),
        ("SceneFeed", "Jitter", Some(on_off(settings.scene_feed_jitter))),
        ("SceneFeed", "DlssMode", Some(scene_feed_dlss_mode(&settings.scene_feed_dlss_mode))),
        ("SceneFeed", "OptiDlssMode", Some(scene_feed_mode(&settings.scene_feed_opti_dlss_mode, "auto"))),
        ("SceneFeed", "OptiUpscaleOnly", Some(on_off(settings.scene_feed_opti_upscale_only))),
        ("SceneFeed", "MipBias", Some(scene_mip_bias(&settings.scene_feed_mip_bias))),
        ("SceneFeed", "LayerView", Some(scene_layer_view(&settings.scene_feed_layer_view))),
        ("SceneFeed", "LayerViewOpacity", Some(settings.scene_feed_layer_view_opacity.clamp(10, 100).to_string())),
        ("SceneFeed", "LayerViewHudless", Some(on_off(settings.scene_feed_layer_view_hudless))),
        ("SceneFeed", "GameMotionBlur", Some(on_off(settings.scene_feed_game_motion_blur))),
        ("SceneFeed", "GameTaa", Some(on_off(settings.scene_feed_game_taa))),
        ("SceneFeed", "GameSpeed", Some(on_off(settings.scene_feed_game_speed))),
    ]);
    values
}

fn merge_preferences(path: &Path, settings: &GameSettings, hair:bool) -> Result<Option<String>, String> {
    let (text, encoding) = match std::fs::read(path) {
        Ok(bytes) => decode_text(&bytes),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => (String::new(), IniEncoding::Utf8),
        Err(error) => return Err(format!("cannot read {}: {error}",path.display())),
    };
    let mut existing=GameSettings::default();
    let mut values=if hair {
        advanced::read(&ini_entries(&text),&mut existing,true);
        Vec::new()
    } else {
        read_preferences(&text,&mut existing);
        ini_values(settings)
    };
    if !hair && settings.fps_unlock!=existing.fps_unlock {
        values.push(("FromSoftware","FpsUnlock",Some(on_off(settings.fps_unlock))));
    }
    if !hair && settings.frame_rate_limit!=existing.frame_rate_limit {
        let cap=settings.frame_rate_limit;
        values.push(("FromSoftware","FrameRateLimit",Some(if cap==0 {0} else {cap.clamp(30,360)}.to_string())));
        if cap==0 {values.push(("EldenRing","FrameRateLimit",None));}
    }
    values.extend(advanced::changes(settings,&existing,hair));
    if values.is_empty() {return Ok(None);}
    let merged = merge_ini(&text, &values);
    if merged==text {return Ok(None);}
    replace_file(path, &encode_text(&merged, encoding))
}

fn replace_file(path: &Path, bytes: &[u8]) -> Result<Option<String>, String> {
    let temporary = temporary_beside(path);
    if let Err(error) = std::fs::write(&temporary, bytes) {
        let _ = std::fs::remove_file(&temporary);
        return Err(format!("cannot write {}: {error}", path.display()));
    }

    match std::fs::rename(&temporary, path) {
        Ok(()) => Ok(None),
        Err(_) => {
            // A game holding the file open blocks the rename but not a direct
            // overwrite, so try that before giving up.
            let _ = std::fs::remove_file(&temporary);
            std::fs::write(path, bytes)
                .map_err(|error| format!("cannot write {}: {error}", path.display()))?;
            let name = path
                .file_name()
                .map(|name| name.to_string_lossy().to_string())
                .unwrap_or_default();
            Ok(Some(format!("{name} was in use; it was overwritten in place.")))
        }
    }
}

fn temporary_beside(path: &Path) -> PathBuf {
    let mut name = path
        .file_name()
        .map(|name| name.to_os_string())
        .unwrap_or_default();
    // Not ".tmp": the mod saves its own control file through that exact name.
    name.push(".gui.tmp");
    path.with_file_name(name)
}

// The mod writes its preferences with the Windows profile API, which keeps a
// file it created itself in UTF-16; reading and writing both encodings keeps
// the language name and the layout scale intact.
#[derive(Clone, Copy)]
enum IniEncoding {
    Utf8,
    Utf8Bom,
    Utf16,
}

fn decode_text(bytes: &[u8]) -> (String, IniEncoding) {
    if bytes.starts_with(&[0xFF, 0xFE]) {
        let units: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .collect();
        return (String::from_utf16_lossy(&units), IniEncoding::Utf16);
    }
    let text = String::from_utf8_lossy(bytes);
    (
        text.trim_start_matches('\u{feff}').to_string(),
        if text.starts_with('\u{feff}') { IniEncoding::Utf8Bom } else { IniEncoding::Utf8 },
    )
}

fn encode_text(text: &str, encoding: IniEncoding) -> Vec<u8> {
    match encoding {
        IniEncoding::Utf8 => text.as_bytes().to_vec(),
        IniEncoding::Utf8Bom => format!("\u{feff}{text}").into_bytes(),
        IniEncoding::Utf16 => {
            let mut bytes = vec![0xFF, 0xFE];
            for unit in text.encode_utf16() {
                bytes.extend_from_slice(&unit.to_le_bytes());
            }
            bytes
        }
    }
}

fn split_comment<'a>(key:&str, raw:&'a str) -> (&'a str,&'a str) {
    if !key.eq_ignore_ascii_case("StreamlinePath") && !key.eq_ignore_ascii_case("CensusDir") {
        for (index,_) in raw.match_indices([';', '#']) {
            let before=&raw[..index];
            if before.ends_with([' ', '\t']) {return raw.split_at(before.trim_end().len());}
        }
    }
    (raw,"")
}

fn merge_ini(text: &str, values: &[(&str, &str, Option<String>)]) -> String {
    let newline = if text.contains("\r\n") || text.is_empty() { "\r\n" } else { "\n" };
    let mut lines: Vec<String> = if text.is_empty() {
        Vec::new()
    } else {
        text.split('\n')
            .map(|line| line.trim_end_matches('\r').to_string())
            .collect()
    };
    if text.ends_with('\n') && !lines.is_empty() {
        lines.pop();
    }

    let sections = ini_sections(&lines);
    let mut missing: Vec<usize> = Vec::new();
    let mut remove: Vec<usize> = Vec::new();
    for (value_index, (section, key, value)) in values.iter().enumerate() {
        let (section, key) = (*section, *key);
        let mut found = false;
        if let Some((_, start, end)) = sections
            .iter()
            .find(|(name, _, _)| name.eq_ignore_ascii_case(section))
        {
            for index in start + 1..*end {
                let Some((line_key, old)) = lines[index].split_once('=') else {
                    continue;
                };
                if !line_key.trim().eq_ignore_ascii_case(key) {
                    continue;
                }
                found = true;
                let (prior,comment)=split_comment(key,old);
                match value {
                    Some(value) if prior.trim()==value => (),
                    Some(value) => {
                        let spaces=&prior[..prior.len()-prior.trim_start().len()];
                        lines[index]=format!("{line_key}={spaces}{value}{comment}");
                    }
                    None if !comment.is_empty() => lines[index]=comment.trim_start().to_owned(),
                    None => remove.push(index),
                }
                break;
            }
        }
        if !found && value.is_some() {
            missing.push(value_index);
        }
    }

    // Removing shifts everything after the line, so the insert positions below
    // are worked out once the keys are gone.
    remove.sort_unstable_by(|left, right| right.cmp(left));
    for index in remove {
        lines.remove(index);
    }

    let sections = ini_sections(&lines);
    let mut inserts: Vec<(usize, Vec<String>)> = Vec::new();
    let mut new_sections: Vec<(&str, Vec<String>)> = Vec::new();
    for value_index in missing {
        let (section, key) = (values[value_index].0, values[value_index].1);
        let Some(value) = &values[value_index].2 else {
            continue;
        };
        let line = format!("{key}={value}");
        if let Some((_, start, end)) = sections
            .iter()
            .find(|(name, _, _)| name.eq_ignore_ascii_case(section))
        {
            let mut at = *end;
            while at > start + 1 && lines[at - 1].trim().is_empty() {
                at -= 1;
            }
            match inserts.iter_mut().find(|(position, _)| *position == at) {
                Some((_, group)) => group.push(line),
                None => inserts.push((at, vec![line])),
            }
        } else {
            match new_sections.iter_mut().find(|(name, _)| name.eq_ignore_ascii_case(section)) {
                Some((_, group)) => group.push(line),
                None => new_sections.push((section, vec![line])),
            }
        }
    }

    inserts.sort_by(|left, right| right.0.cmp(&left.0));
    for (at, group) in inserts {
        for (offset, line) in group.into_iter().enumerate() {
            lines.insert(at + offset, line);
        }
    }

    for (section, group) in new_sections {
        let blank = lines
            .iter()
            .any(|line| !line.trim().is_empty())
            && !lines.last().map(|line| line.trim().is_empty()).unwrap_or(true);
        if blank {
            lines.push(String::new());
        }
        lines.push(format!("[{section}]"));
        lines.extend(group);
    }

    let mut output = lines.join(newline);
    if !output.is_empty() {
        output.push_str(newline);
    }
    output
}

fn ini_sections(lines: &[String]) -> Vec<(String, usize, usize)> {
    let mut sections: Vec<(String, usize, usize)> = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        if let Some(name) = ini_section_name(line) {
            if let Some(previous) = sections.last_mut() {
                previous.2 = index;
            }
            sections.push((name, index, lines.len()));
        }
    }
    sections
}

fn ini_section_name(line: &str) -> Option<String> {
    let rest = line.trim().strip_prefix('[')?;
    let (name, _) = rest.split_once(']')?;
    let name = name.trim();
    if name.is_empty() {
        return None;
    }
    Some(name.to_ascii_lowercase())
}

fn ini_entries(text: &str) -> Vec<(String, String, String)> {
    let mut section = String::new();
    let mut entries = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
            continue;
        }
        if let Some(name) = ini_section_name(line) {
            section = name;
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            entries.push((
                section.clone(),
                key.trim().to_ascii_lowercase(),
                split_comment(key.trim(),value).0.trim().to_owned(),
            ));
        }
    }
    entries
}

fn ini_value<'a>(
    entries: &'a [(String, String, String)],
    section: &str,
    key: &str,
) -> Option<&'a str> {
    entries
        .iter()
        .find(|(entry_section, entry_key, _)| {
            entry_section.eq_ignore_ascii_case(section) && entry_key.eq_ignore_ascii_case(key)
        })
        .map(|(_, _, value)| value.as_str())
}

fn read_language(value: &str) -> String {
    let value = value.trim();
    if value.is_empty() || value.eq_ignore_ascii_case("auto") {
        "auto".to_string()
    } else if value.eq_ignore_ascii_case("en") {
        "en".to_string()
    } else {
        value.to_string()
    }
}

fn read_bool(value: &str) -> Option<bool> {
    match value.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "on" => Some(true),
        "0" | "false" | "off" => Some(false),
        _ => None,
    }
}

fn on_off(value: bool) -> String {
    (if value { "1" } else { "0" }).to_string()
}

fn valid_preset(value: u32, allowed: &[u32]) -> u32 {
    if allowed.contains(&value) {
        value
    } else {
        0
    }
}

fn integer(object: &Map<String, Value>, key: &str) -> Option<u32> {
    let value = object.get(key)?;
    if let Some(number) = value.as_u64() {
        return Some(number as u32);
    }
    value.as_f64().map(|number| number.max(0.0) as u32)
}

fn flag(object: &Map<String, Value>, key: &str) -> bool {
    object.get(key).and_then(Value::as_bool).unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("mfg-settings-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    fn sample() -> GameSettings {
        GameSettings {
            mode: "dynamic".to_string(),
            multiplier: 4,
            dynamic_target_frame_rate: 144,
            dynamic_lock_to_refresh_rate: false,
            dynamic_custom_target_frame_rate: 144,
            dlssg_preset: 3,
            dlss_sr_preset: 13,
            dlss_rr_preset: 5,
            vsync_mode: 2,
            reflex_frame_limit_fps: 120,
            generated_only_debug: true,
            interval_logging: true,
            language: "zh-CN".to_string(),
            toggle_key: "9".to_string(),
            pinned_fps: true,
            layout_scale: "1.25".to_string(),
            rtx30_flip_metering: Some(false),
            gpu_name_override: true,
            ..GameSettings::default()
        }
    }

    #[test]
    fn the_control_file_round_trips() {
        let game = scratch("roundtrip");
        let settings = sample();

        let applied = write(&game, &settings).unwrap();
        assert!(applied.ok, "warnings: {:?}", applied.warnings);
        assert!(applied.warnings.is_empty(), "warnings: {:?}", applied.warnings);

        let read_back = read(&game).unwrap();
        assert!(read_back.has_control_file);
        assert!(read_back.has_ini_file);
        assert_eq!(read_back.mode, settings.mode);
        assert_eq!(read_back.multiplier, settings.multiplier);
        assert_eq!(read_back.dynamic_target_frame_rate, 144);
        assert_eq!(read_back.dynamic_lock_to_refresh_rate, false);
        assert_eq!(read_back.dynamic_custom_target_frame_rate, 144);
        assert_eq!(read_back.dlssg_preset, 3);
        assert_eq!(read_back.dlss_sr_preset, 13);
        assert_eq!(read_back.dlss_rr_preset, 5);
        assert_eq!(read_back.vsync_mode, 2);
        assert_eq!(read_back.reflex_frame_limit_fps, 120);
        assert_eq!(read_back.generated_only_debug, true);
        assert_eq!(read_back.interval_logging, true);
        assert_eq!(read_back.language, "zh-CN");
        assert_eq!(read_back.toggle_key, "9");
        assert_eq!(read_back.pinned_fps, true);
        assert_eq!(read_back.layout_scale, "1.25");
        assert_eq!(read_back.rtx30_flip_metering, Some(false));
        assert_eq!(read_back.gpu_name_override, true);

        let _ = std::fs::remove_dir_all(&game);
    }

    #[test]
    fn follow_game_is_written_when_the_mode_is_follow() {
        let game = scratch("follow");
        let settings = GameSettings {
            mode: "follow".to_string(),
            multiplier: 3,
            ..GameSettings::default()
        };
        write(&game, &settings).unwrap();

        let text = std::fs::read_to_string(game.join(CONTROL_FILE)).unwrap();
        assert!(text.contains("\"followGame\": true"), "{text}");
        assert!(text.contains("\"mode\": \"follow\""), "{text}");
        let read_back = read(&game).unwrap();
        assert_eq!(read_back.mode, "follow");
        assert_eq!(read_back.multiplier, 3);
        let _ = std::fs::remove_dir_all(&game);
    }

    #[test]
    fn missing_control_file_gives_the_defaults() {
        let game = scratch("empty");
        let settings = read(&game).unwrap();
        assert_eq!(settings.mode, "follow");
        assert_eq!(settings.multiplier, 2);
        assert_eq!(settings.language, "auto");
        assert_eq!(settings.rtx30_flip_metering, None);
        assert!(!settings.has_control_file);
        assert!(!settings.has_ini_file);
        let _ = std::fs::remove_dir_all(&game);
    }

    #[test]
    fn mode_follows_follow_game_when_the_key_is_absent() {
        let game = scratch("legacy");
        std::fs::write(
            game.join(CONTROL_FILE),
            "{\"multiplier\":5,\"followGame\":true}",
        )
        .unwrap();
        assert_eq!(read(&game).unwrap().mode, "follow");

        std::fs::write(game.join(CONTROL_FILE), "{\"multiplier\":5}").unwrap();
        let settings = read(&game).unwrap();
        assert_eq!(settings.mode, "fixed");
        assert_eq!(settings.multiplier, 5);
        let _ = std::fs::remove_dir_all(&game);
    }

    #[test]
    fn the_ini_merge_keeps_comments_and_unknown_keys() {
        let game = scratch("merge");
        let original = "; written by hand\r\n\
[Overlay]\r\n\
Language=auto\r\n\
ToggleKey=8\r\n\
FirstLaunchMenuShown=1\r\n\
\r\n\
[Other]\r\n\
Thing=7\r\n\
\r\n\
; trailing note\r\n";
        std::fs::write(game.join(UI_INI), original).unwrap();

        let settings = GameSettings {
            language: "en".to_string(),
            toggle_key: "8".to_string(),
            pinned_fps: true,
            layout_scale: "1.5".to_string(),
            rtx30_flip_metering: Some(true),
            ..GameSettings::default()
        };
        write(&game, &settings).unwrap();

        let text = std::fs::read_to_string(game.join(UI_INI)).unwrap();
        assert!(text.contains("; written by hand"), "{text}");
        assert!(text.contains("; trailing note"), "{text}");
        assert!(text.contains("FirstLaunchMenuShown=1"), "{text}");
        assert!(text.contains("Thing=7"), "{text}");
        assert!(text.contains("Language=en"), "{text}");
        assert!(text.contains("PinnedFps=1"), "{text}");
        assert!(text.contains("LayoutScale=1.5"), "{text}");
        assert!(text.contains("Rtx30FlipMetering=1"), "{text}");
        assert!(text.contains("[Compatibility]"), "{text}");
        assert!(!text.contains("Language=auto"), "{text}");
        // The file was CRLF before, so it stays CRLF.
        assert!(text.contains("\r\n"));

        let read_back = read(&game).unwrap();
        assert_eq!(read_back.language, "en");
        assert_eq!(read_back.toggle_key, "8");
        assert!(read_back.pinned_fps);
        assert_eq!(read_back.layout_scale, "1.5");
        assert_eq!(read_back.rtx30_flip_metering, Some(true));
        let _ = std::fs::remove_dir_all(&game);
    }

    #[test]
    fn unknown_control_keys_survive_a_save() {
        let game = scratch("carry");
        std::fs::write(
            game.join(CONTROL_FILE),
            "{\"multiplier\":2,\"followGame\":true,\"xessModel\":1,\
             \"optiScalerUi\":\"optiscaler\",\"futureKey\":{\"flag\":true}}",
        )
        .unwrap();

        let settings = GameSettings {
            mode: "fixed".to_string(),
            multiplier: 3,
            dlss_sr_preset: 12,
            dlss_rr_preset: 6,
            opti_scaler_ui: Some("optiscaler".to_string()),
            ..GameSettings::default()
        };
        write(&game, &settings).unwrap();

        let text = std::fs::read_to_string(game.join(CONTROL_FILE)).unwrap();
        let control: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(control["multiplier"], 3);
        assert_eq!(control["mode"], "fixed");
        assert_eq!(control["followGame"], false);
        assert_eq!(control["dlssSrPreset"], 12);
        assert_eq!(control["dlssRrPreset"], 6);
        assert_eq!(control["version"], 13);
        // The mod's own settings are none of the app's business.
        assert_eq!(control["xessModel"], 1);
        assert_eq!(control["optiScalerUi"], "optiscaler");
        assert_eq!(control["futureKey"]["flag"], true);

        // optiScalerUi is ours now: unset means the mod default, key removed.
        write(&game, &GameSettings::default()).unwrap();
        let text = std::fs::read_to_string(game.join(CONTROL_FILE)).unwrap();
        let control: Value = serde_json::from_str(&text).unwrap();
        assert!(control.get("optiScalerUi").is_none());
        assert_eq!(control["xessModel"], 1);
        let _ = std::fs::remove_dir_all(&game);
    }

    #[test]
    fn unset_flip_metering_removes_the_key() {
        let game = scratch("unset");
        std::fs::write(
            game.join(UI_INI),
            "[Compatibility]\r\nRtx30FlipMetering=1\r\nGpuNameOverride=1\r\n",
        )
        .unwrap();
        assert_eq!(read(&game).unwrap().rtx30_flip_metering, Some(true));

        let settings = GameSettings {
            rtx30_flip_metering: None,
            ..GameSettings::default()
        };
        write(&game, &settings).unwrap();

        let text = std::fs::read_to_string(game.join(UI_INI)).unwrap();
        assert!(!text.contains("Rtx30FlipMetering"), "{text}");
        assert!(text.contains("GpuNameOverride=0"), "{text}");
        assert_eq!(read(&game).unwrap().rtx30_flip_metering, None);
        let _ = std::fs::remove_dir_all(&game);
    }

    #[test]
    fn ini_booleans_take_the_words_the_mod_takes() {
        let game = scratch("bools");
        let cases = [
            ("1", Some(true)),
            ("TRUE", Some(true)),
            ("on", Some(true)),
            ("0", Some(false)),
            (" False ", Some(false)),
            ("off", Some(false)),
            ("maybe", None),
            ("", None),
        ];
        for (value, expected) in cases {
            std::fs::write(
                game.join(UI_INI),
                format!(
                    "[Overlay]\nPinnedFps={value}\n[Compatibility]\nRtx30FlipMetering={value}\nGpuNameOverride={value}\n"
                ),
            )
            .unwrap();
            let settings = read(&game).unwrap();
            assert_eq!(settings.rtx30_flip_metering, expected, "Rtx30FlipMetering={value}");
            assert_eq!(settings.pinned_fps, expected == Some(true), "PinnedFps={value}");
            assert_eq!(
                settings.gpu_name_override,
                expected == Some(true),
                "GpuNameOverride={value}"
            );
        }
        let _ = std::fs::remove_dir_all(&game);
    }

    #[test]
    fn an_unknown_section_does_not_supply_values() {
        let game = scratch("section");
        std::fs::write(
            game.join(UI_INI),
            "[Other]\nLanguage=en\nGpuNameOverride=1\n",
        )
        .unwrap();
        let settings = read(&game).unwrap();
        assert_eq!(settings.language, "auto");
        assert!(!settings.gpu_name_override);
        let _ = std::fs::remove_dir_all(&game);
    }

    #[test]
    fn the_writer_clamps_what_the_mod_rejects() {
        let game = scratch("clamp");
        let settings = GameSettings {
            mode: "dynamic".to_string(),
            multiplier: 9,
            dynamic_lock_to_refresh_rate: false,
            dynamic_custom_target_frame_rate: 5000,
            dlssg_preset: 7,
            dlss_sr_preset: 7,
            dlss_rr_preset: 3,
            vsync_mode: 5,
            reflex_frame_limit_fps: 5000,
            ..GameSettings::default()
        };
        write(&game, &settings).unwrap();

        let text = std::fs::read_to_string(game.join(CONTROL_FILE)).unwrap();
        let control: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(control["multiplier"], 6);
        assert_eq!(control["dynamicTargetFrameRate"], 1000);
        assert_eq!(control["dlssgPreset"], 3);
        assert_eq!(control["dlssSrPreset"], 0);
        assert_eq!(control["dlssRrPreset"], 0);
        assert_eq!(control["vsyncMode"], 2);
        assert_eq!(control["reflexFrameLimitFps"], 1000);
        assert_eq!(control["version"], 13);
        let _ = std::fs::remove_dir_all(&game);
    }

    #[test]
    fn the_preset_defaults_marker_is_kept() {
        let game = scratch("presetmarker");
        write(&game, &GameSettings::default()).unwrap();
        let text = std::fs::read_to_string(game.join(CONTROL_FILE)).unwrap();
        let control: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(control["dlssgDefaults"], 1);

        std::fs::write(game.join(CONTROL_FILE), "{\"dlssgDefaults\": 2}\n").unwrap();
        write(&game, &GameSettings::default()).unwrap();
        let text = std::fs::read_to_string(game.join(CONTROL_FILE)).unwrap();
        let control: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(control["dlssgDefaults"], 2);
        let _ = std::fs::remove_dir_all(&game);
    }

    #[test]
    fn an_oversized_control_file_is_refused() {
        let game = scratch("oversize");
        let big = "x".repeat(5000);
        std::fs::write(game.join(CONTROL_FILE), format!("{{\"foreign\": \"{big}\"}}\n")).unwrap();
        let applied = write(&game, &GameSettings::default()).unwrap();
        assert!(!applied.ok);
        assert!(
            applied.warnings.iter().any(|warning| warning.contains("4096")),
            "{:?}",
            applied.warnings
        );
        let text = std::fs::read_to_string(game.join(CONTROL_FILE)).unwrap();
        assert!(text.contains("\"foreign\""), "the oversized file was replaced");
        let _ = std::fs::remove_dir_all(&game);
    }

    #[test]
    fn a_big_control_file_compacts_instead_of_failing() {
        let game = scratch("compact");
        let mut foreign = Map::new();
        for i in 0..400 {
            foreign.insert(format!("k{i}"), Value::from(1));
        }
        std::fs::write(
            game.join(CONTROL_FILE),
            serde_json::to_string(&Value::Object(foreign)).unwrap(),
        )
        .unwrap();
        write(&game, &GameSettings::default()).unwrap();
        let text = std::fs::read_to_string(game.join(CONTROL_FILE)).unwrap();
        assert!(text.len() <= CONTROL_MAX_BYTES, "{}", text.len());
        assert!(!text.contains("\n  "), "still pretty printed");
        let _ = std::fs::remove_dir_all(&game);
    }

    #[test]
    fn the_xemfg_route_is_written_and_cleared() {
        let game = scratch("xemfgroute");
        let settings = GameSettings {
            xemfg_streamline: Some(2),
            ..GameSettings::default()
        };
        write(&game, &settings).unwrap();
        let text = std::fs::read_to_string(game.join(CONTROL_FILE)).unwrap();
        let control: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(control["xemfgStreamline"], 2);

        write(&game, &GameSettings::default()).unwrap();
        let text = std::fs::read_to_string(game.join(CONTROL_FILE)).unwrap();
        let control: Value = serde_json::from_str(&text).unwrap();
        assert!(control.get("xemfgStreamline").is_none());
        let _ = std::fs::remove_dir_all(&game);
    }

    #[test]
    fn writing_needs_a_folder_that_exists() {
        let game = scratch("missing").join("gone");
        assert!(write(&game, &GameSettings::default()).is_err());
    }

    #[test]
    fn a_utf16_preference_file_stays_utf16() {
        let game = scratch("utf16");
        let mut bytes = vec![0xFF, 0xFE];
        for unit in "[Overlay]\r\nLanguage=zh-CN\r\n".encode_utf16() {
            bytes.extend_from_slice(&unit.to_le_bytes());
        }
        std::fs::write(game.join(UI_INI), bytes).unwrap();

        assert_eq!(read(&game).unwrap().language, "zh-CN");
        write(&game, &GameSettings::default()).unwrap();

        let bytes = std::fs::read(game.join(UI_INI)).unwrap();
        assert!(bytes.starts_with(&[0xFF, 0xFE]));
        let units: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .collect();
        let text = String::from_utf16(&units).unwrap();
        assert!(text.contains("Language=auto"), "{text}");
        let _ = std::fs::remove_dir_all(&game);
    }

    #[test]
    fn v18_control_and_scene_feed_settings_round_trip() {
        let game = scratch("v18");
        let settings = GameSettings {
            mode: "fixed".into(),
            multiplier: 1,
            dynamic_max_multiplier: 4,
            xemfg_block_hudless: true,
            scene_feed_enabled: true,
            scene_feed_bridge_vulkan: false,
            scene_feed_dlss: true,
            scene_feed_jitter: false,
            scene_feed_dlss_mode: "quality".into(),
            scene_feed_opti_dlss_mode: "balanced".into(),
            scene_feed_opti_upscale_only: true,
            scene_feed_mip_bias: "-1.50".into(),
            scene_feed_layer_view: "check".into(),
            scene_feed_layer_view_opacity: 60,
            scene_feed_layer_view_hudless: false,
            scene_feed_game_motion_blur: true,
            scene_feed_game_taa: true,
            scene_feed_game_speed: false,
            ..GameSettings::default()
        };
        write(&game, &settings).unwrap();
        let control: Value = serde_json::from_str(&std::fs::read_to_string(game.join(CONTROL_FILE)).unwrap()).unwrap();
        assert_eq!(control["multiplier"], 1);
        assert_eq!(control["dynamicMaxMultiplier"], 4);
        assert_eq!(control["xemfgBlockHudless"], true);
        assert_eq!(control["vsyncChosen"], 1);
        let ini = std::fs::read_to_string(game.join(UI_INI)).unwrap();
        assert!(ini.contains("MipBias=-1.50"), "{ini}");
        assert!(ini.contains("OptiUpscaleOnly=1"), "{ini}");
        assert!(ini.contains("LayerView=check"), "{ini}");
        assert!(ini.contains("GameMotionBlur=1"), "{ini}");
        let back = read(&game).unwrap();
        assert_eq!(back.multiplier, 1);
        assert_eq!(back.dynamic_max_multiplier, 4);
        assert!(back.xemfg_block_hudless);
        assert!(!back.scene_feed_jitter);
        assert!(!back.scene_feed_bridge_vulkan);
        assert!(ini.contains("BridgeVulkan=0"), "{ini}");
        assert_eq!(back.scene_feed_dlss_mode, "quality");
        assert_eq!(back.scene_feed_opti_dlss_mode, "balanced");
        assert!(back.scene_feed_opti_upscale_only);
        assert_eq!(back.scene_feed_mip_bias, "-1.50");
        assert_eq!(back.scene_feed_layer_view, "check");
        assert_eq!(back.scene_feed_layer_view_opacity, 60);
        assert!(!back.scene_feed_layer_view_hudless);
        assert!(back.scene_feed_game_motion_blur);
        assert!(back.scene_feed_game_taa);
        assert!(!back.scene_feed_game_speed);
        let _ = std::fs::remove_dir_all(&game);
    }

    #[test]
    fn odd_scene_feed_values_fall_back_safely() {
        let game = scratch("v18-invalid");
        std::fs::write(game.join(CONTROL_FILE), r#"{"dynamicMaxMultiplier":8,"xemfgAllow1x":0}"#).unwrap();
        let text = "[SceneFeed]\nEnabled=maybe\nDlss=off\nMipBias=sharp\nDlssMode=quality\nOptiDlssMode=auto\nLayerView=vectors\nLayerViewOpacity=3\nGameTaa=1\n";
        std::fs::write(game.join(UI_INI), text).unwrap();
        let settings = read(&game).unwrap();
        assert_eq!(settings.dynamic_max_multiplier, 0);
        assert!(!settings.xemfg_allow1x);
        assert!(settings.scene_feed_enabled);
        assert!(!settings.scene_feed_dlss);
        assert_eq!(settings.scene_feed_mip_bias, "sharp");
        assert_eq!(settings.scene_feed_dlss_mode, "quality");
        assert_eq!(settings.scene_feed_opti_dlss_mode, "auto");
        assert_eq!(settings.scene_feed_layer_view, "motion");
        assert_eq!(settings.scene_feed_layer_view_opacity, 10);
        assert!(settings.scene_feed_game_taa);
        let _ = std::fs::remove_dir_all(&game);
    }

    #[test]
    fn quality_settings_do_not_overwrite_other_upscalers() {
        let game=scratch("quality-modes");
        std::fs::write(game.join(CONTROL_FILE),r#"{"futureFlag":17,"xemfgFrames":1,"dlssQualityPercent":72}"#).unwrap();
        std::fs::write(game.join(UI_INI),"\u{feff}[SceneFeed]\r\nDlssMode = balanced ; retained\r\nOptiDlssMode=quality\r\nOtherFlag=1\r\n").unwrap();
        let mut profile=read(&game).unwrap();
        assert_eq!(profile.xemfg_frames,1);
        assert_eq!(profile.scene_feed_dlss_mode,"balanced");
        profile.scene_feed_dlss_mode="dynamic".into();
        profile.dlss_dynamic_low=42;
        profile.dlss_dynamic_high=78;
        for mode in 0..=7 {
            profile.dlss_quality=mode;
            assert!(write(&game,&profile).unwrap().ok);
            let back=read(&game).unwrap();
            assert_eq!(back.dlss_quality,mode);
            assert_eq!((back.dlss_quality_percent,back.dlss_dynamic_low,back.dlss_dynamic_high),(72,42,78));
            assert_eq!(back.xemfg_frames,1);
            assert_eq!(back.scene_feed_dlss_mode,"dynamic");
            assert_eq!(back.scene_feed_opti_dlss_mode,"quality");
        }
        let ini=std::fs::read_to_string(game.join(UI_INI)).unwrap();
        assert!(ini.starts_with("\u{feff}[SceneFeed]\r\nDlssMode = dynamic ; retained\r\n"));
        assert!(ini.contains("OtherFlag=1"));
        assert!(!game.join(HAIR_INI).exists());
        assert_eq!(existing_control(&game.join(CONTROL_FILE)).unwrap()["futureFlag"],17);
        std::fs::remove_dir_all(game).unwrap();
    }

    #[test]
    fn quality_and_xemfg_ranges_follow_the_mod() {
        let game=scratch("dlss-bounds");
        std::fs::write(game.join(CONTROL_FILE),r#"{"dlssQuality":8,"dlssDynamicLow":87,"dlssDynamicHigh":32,"dlssQualityPercent":101,"xemfgFrames":1,"xemfgDynamic":true}"#).unwrap();
        let mut form=read(&game).unwrap();
        assert_eq!((form.dlss_quality,form.dlss_quality_percent,form.dlss_dynamic_low,form.dlss_dynamic_high),(0,67,87,87));
        assert_eq!(form.xemfg_frames,2);
        form.dlss_dynamic_low=0;
        form.dlss_dynamic_high=12;
        form.dlss_quality_percent=1000;
        form.scene_feed_opti_dlss_mode="dynamic".into();
        form.dynamic_lock_to_refresh_rate=false;
        form.dynamic_custom_target_frame_rate=1;
        assert!(write(&game,&form).unwrap().ok);
        let back=read(&game).unwrap();
        assert_eq!((back.dlss_dynamic_low,back.dlss_dynamic_high,back.dlss_quality_percent),(30,50,100));
        assert_eq!(back.scene_feed_opti_dlss_mode,"auto");
        assert_eq!(back.dynamic_target_frame_rate,1);
        std::fs::remove_dir_all(game).unwrap();
    }

    #[test]
    fn advanced_fields_round_trip_and_reset_in_their_own_files() {
        let game=scratch("advanced");
        let hair=game.join(HAIR_INI);
        std::fs::write(&hair,encode_text("[RtxHair]\r\nUniversal=0\r\n; hand tuned\r\n",IniEncoding::Utf16)).unwrap();
        let mut form=read(&game).unwrap();
        for group in advanced::GROUPS {
            for field in group.fields {
                let raw=match field.kind {
                    advanced::Kind::Toggle=>if field.initial=="1" {"off"} else {"on"},
                    advanced::Kind::Choice(items)=>items.last().unwrap().1,
                    advanced::Kind::Degrees=>"82.5",
                    advanced::Kind::Folder=>r"D:\Games\A #1; test",
                };
                field.set(&mut form,field.normalize(raw).unwrap());
            }
        }
        assert_eq!(form.advanced.len(),56);
        assert!(write(&game,&form).unwrap().ok);
        assert_eq!(read(&game).unwrap().advanced,form.advanced);
        let bytes=std::fs::read(&hair).unwrap();
        assert!(bytes.starts_with(&[255,254]));
        let text=decode_text(&bytes).0;
        assert!(text.contains("Universal=0\r\n; hand tuned"));
        assert!(text.contains("SharedVertices=0"));
        assert!(!std::fs::read_to_string(game.join(UI_INI)).unwrap().contains("SharedVertices"));
        form.advanced.clear();
        assert!(write(&game,&form).unwrap().ok);
        assert!(read(&game).unwrap().advanced.is_empty());
        assert!(decode_text(&std::fs::read(&hair).unwrap()).0.contains("SharedVertices=1"));
        std::fs::remove_dir_all(game).unwrap();
    }

    #[test]
    fn legacy_fromsoftware_cap_can_be_cleared() {
        let game=scratch("fromsoftware");
        std::fs::write(game.join(UI_INI),"[EldenRing]\nFpsUnlock=0\nFrameRateLimit=900\n[FromSoftware]\nFrameRateLimit=0\n[SceneFeed]\nUnityView=off\n").unwrap();
        let mut profile=read(&game).unwrap();
        assert!(!profile.fps_unlock);
        assert_eq!(profile.frame_rate_limit,360);
        assert_eq!(profile.advanced["CameraRead"],"0");
        profile.fps_unlock=true;
        profile.frame_rate_limit=0;
        profile.advanced.clear();
        assert!(write(&game,&profile).unwrap().ok);
        let back=read(&game).unwrap();
        assert!(back.fps_unlock);
        assert_eq!(back.frame_rate_limit,0);
        assert!(back.advanced.is_empty());
        std::fs::remove_dir_all(game).unwrap();
    }

    #[test]
    fn corrupt_control_and_invalid_ini_values_are_not_overwritten() {
        let game=scratch("refuse");
        let mut form=GameSettings::default();
        form.advanced.insert("StreamlinePath".into(),"invalid\nForce=1".into());
        assert!(write(&game,&form).is_err());
        assert!(!game.join(CONTROL_FILE).exists());
        form.advanced.clear();
        let json=game.join(CONTROL_FILE);
        std::fs::write(&json,"{unfinished").unwrap();
        assert!(!write(&game,&form).unwrap().ok);
        assert!(existing_control(&game.join(CONTROL_FILE)).is_err());
        assert_eq!(std::fs::read_to_string(json).unwrap(),"{unfinished");
        assert!(!game.join(UI_INI).exists());
        std::fs::remove_dir_all(game).unwrap();
    }

    #[test]
    fn v181_migrates_the_old_scene_feed_quality_and_holds_game_speed_by_default() {
        let game = scratch("v181-defaults");
        std::fs::write(game.join(CONTROL_FILE), "{}").unwrap();
        std::fs::write(
            game.join(UI_INI),
            "[SceneFeed]\nDlssMode=game\nGameSpeed=0\nBridgeVulkan=0\nObserveVulkan=0\nPictureLayers=1\nDepthContents=0\nInterfaceStands=1\n",
        )
        .unwrap();
        let old = read(&game).unwrap();
        assert_eq!(old.scene_feed_dlss_mode, "dlaa", "v1.8.1 reads the old game mode as DLAA");
        assert!(!old.scene_feed_game_speed);
        assert!(!old.scene_feed_bridge_vulkan);
        write(&game, &old).unwrap();
        let saved = std::fs::read_to_string(game.join(UI_INI)).unwrap();
        for untouched in ["ObserveVulkan=0", "PictureLayers=1", "DepthContents=0", "InterfaceStands=1"] {
            assert!(saved.contains(untouched), "internal preference {untouched} must survive a save: {saved}");
        }

        std::fs::write(game.join(UI_INI), "[SceneFeed]\nEnabled=1\n").unwrap();
        let defaults = read(&game).unwrap();
        assert_eq!(defaults.scene_feed_dlss_mode, "performance");
        assert!(defaults.scene_feed_game_speed);
        assert!(defaults.scene_feed_bridge_vulkan, "v1.8.1 enables the Vulkan bridge by default");

        write(&game, &defaults).unwrap();
        let ini = std::fs::read_to_string(game.join(UI_INI)).unwrap();
        assert!(ini.contains("DlssMode=performance"), "{ini}");
        assert!(ini.contains("GameSpeed=1"), "{ini}");
        assert!(ini.contains("BridgeVulkan=1"), "{ini}");
        let _ = std::fs::remove_dir_all(&game);
    }
}
