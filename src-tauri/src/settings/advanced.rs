use crate::model::GameSettings;

pub(crate) const HAIR_INI: &str = "RTXMFG.RtxHair.ini";

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Toggle,
    Choice(&'static [(&'static str, &'static str)]),
    Degrees,
    Folder,
}

pub(crate) struct Field {
    pub key: &'static str,
    pub label: &'static str,
    pub initial: &'static str,
    pub kind: Kind,
}

const fn toggle(key: &'static str, label: &'static str, on: bool) -> Field {
    Field { key, label, initial: if on { "1" } else { "0" }, kind: Kind::Toggle }
}

const fn choice(key: &'static str, label: &'static str, values: &'static [(&'static str, &'static str)]) -> Field {
    Field { key, label, initial: values[0].0, kind: Kind::Choice(values) }
}

const FLIP: &[(&str, &str)] = &[("auto", "Auto"), ("on", "On"), ("off", "Off")];

pub(crate) struct Group {
    pub section: &'static str,
    pub title: &'static str,
    pub fields: &'static [Field],
}

pub(crate) const GROUPS: &[Group] = &[
    Group { section: "Dlss", title: "Native DLSS", fields: &[
        toggle("EngineScale", "Set render scale in the engine", true),
        toggle("EngineBuffers", "Reuse Cyberpunk render buffers (may cause ghosting)", false),
    ]},
    Group { section: "RtxHair", title: "The Witcher 3", fields: &[
        toggle("SharedVertices", "Share vertices for path traced hair", true),
    ]},
    Group { section: "Overlay", title: "In-game menu", fields: &[
        toggle("MenuHoldsGameInput", "Block game input while the menu is open", true),
        toggle("LatencyInputStart", "Use input start for latency measurements", true),
    ]},
    Group { section: "SceneFeed", title: "Scene feed / Renderer", fields: &[
        choice("Generator", "Frame generator", &[("auto", "Auto"), ("dlssg", "DLSS-G"), ("xemfg", "XeMFG")]),
        choice("FrameQueue", "Frames in queue", &[("0", "Auto"), ("1", "1"), ("2", "2"), ("3", "3")]),
        toggle("BridgeD3D11", "DirectX 11 bridge", true),
        toggle("D3D12", "Attach to DirectX 12 games", true),
        toggle("ObserveVulkan", "Look for Vulkan depth and motion", true),
        choice("VulkanCamera", "Vulkan camera", &[("off", "Off"), ("log", "Log"), ("on", "On")]),
        toggle("Force", "Force scene feed over built-in support", false),
        toggle("Hdr10", "Preserve HDR10", true),
        toggle("FullscreenEmulation", "Emulate fullscreen", true),
        toggle("ScaleOutput", "Scale the output", true),
        toggle("RealPixels", "Use physical pixel dimensions", true),
        toggle("HiddenPresent", "Use a hidden presentation pass", false),
    ]},
    Group { section: "SceneFeed", title: "Scene feed / Game inputs", fields: &[
        toggle("GameInputs", "Read built-in upscaler inputs", true),
        toggle("GameFgTakeover", "Take over game frame generation", true),
        toggle("GameDlss", "Use DLSS with game inputs", true),
        toggle("GameInputCamera", "Read camera from game inputs", true),
        choice("GameInputUpsideDown", "Flip game inputs", FLIP),
        choice("Flip", "Flip scene orientation", FLIP),
        toggle("JitterFlipX", "Reverse horizontal DLSS jitter", false),
        toggle("JitterFlipY", "Reverse vertical DLSS jitter", false),
        toggle("GameJitterFlipX", "Reverse horizontal game jitter", false),
        toggle("GameJitterFlipY", "Reverse vertical game jitter", false),
        toggle("UnityVectors", "Read Unity motion vectors", true),
        toggle("UnityNativeCanvas", "Keep Unity interface at native size", true),
        toggle("UnrealView", "Read Unreal Engine view", true),
    ]},
    Group { section: "SceneFeed", title: "Scene feed / Motion and depth", fields: &[
        choice("Motion", "Motion vectors", &[("auto", "Auto"), ("zero", "Zero"), ("proven", "Proven")]),
        choice("DlssMotion", "Motion required for DLSS", &[("proven", "Proven"), ("any", "Any")]),
        choice("IgnoreVelocity", "Ignore velocity", &[("0", "Off"), ("1", "On"), ("tiles", "Tiles")]),
        toggle("MeasuredMotion", "Estimate missing object motion", true),
        toggle("CarriedLight", "Track moving light", true),
        choice("Depth", "Depth source", &[("scene", "Scene"), ("blank", "Blank")]),
        toggle("DepthContents", "Check depth contents", true),
        toggle("IgnoreDepth", "Ignore scene depth", false),
        toggle("PictureOnly", "Allow picture-only input", true),
        toggle("PictureLayers", "Separate picture layers", false),
        toggle("InterfaceStands", "Hold interface still", false),
    ]},
    Group { section: "SceneFeed", title: "Scene feed / Camera", fields: &[
        choice("CameraMotion", "Camera motion", &[("auto", "Auto"), ("game", "Game"), ("all", "All"), ("judged", "Judged")]),
        Field { key: "GeneratorFov", label: "Vertical field of view (Auto, Standin or 20-120 degrees)", initial: "auto", kind: Kind::Degrees },
        toggle("CameraRead", "Read game camera", true),
        toggle("CameraFill", "Fill gaps with camera motion", true),
        toggle("CameraSolve", "Solve camera movement", true),
        toggle("PictureCamera", "Estimate camera from picture", true),
        toggle("DlssCameraMotion", "Use camera motion for DLSS", true),
        toggle("GeneratorCamera", "Supply camera to frame generator", true),
        toggle("GeneratorPose", "Supply camera pose", true),
    ]},
    Group { section: "SceneFeed", title: "Scene feed / Runtime and diagnostics", fields: &[
        toggle("DriverFiles", "Use driver files", true),
        toggle("NgxCacheOff", "Disable NGX cache", false),
        Field { key: "StreamlinePath", label: "Runtime folder", initial: "", kind: Kind::Folder },
        toggle("Trace", "Trace scene feed in test builds", true),
        toggle("Discovery", "Include discovery report in logs", true),
        Field { key: "CensusDir", label: "Census folder", initial: "", kind: Kind::Folder },
    ]},
];

impl Field {
    pub fn value<'a>(&self, settings: &'a GameSettings) -> &'a str {
        settings.advanced.get(self.key).map_or(self.initial, String::as_str)
    }

    pub fn normalize(&self, raw: &str) -> Option<String> {
        if raw.chars().any(char::is_control) { return None; }
        let raw = raw.trim();
        match self.kind {
            Kind::Toggle => super::read_bool(raw).map(super::on_off),
            Kind::Choice(items) => {
                let lower = raw.to_ascii_lowercase();
                let code = match (self.key, lower.as_str()) {
                    ("Generator", "dlss" | "dlss-g") => "dlssg",
                    ("Generator", "xess" | "xefg") => "xemfg",
                    ("FrameQueue", "auto") => "0",
                    ("CameraMotion", "camera") => "all",
                    ("IgnoreVelocity", "true") => "1",
                    ("IgnoreVelocity", "false") => "0",
                    ("VulkanCamera", "use") | ("Flip" | "GameInputUpsideDown", "flipped") => "on",
                    ("Flip" | "GameInputUpsideDown", "upright") => "off",
                    ("VulkanCamera" | "Flip" | "GameInputUpsideDown", "1" | "true") => "on",
                    ("VulkanCamera" | "Flip" | "GameInputUpsideDown", "0" | "false") => "off",
                    _ => &lower,
                };
                items.iter().find(|(k, label)| *k==code || label.eq_ignore_ascii_case(code)).map(|(k,_)| (*k).to_owned())
            }
            Kind::Degrees => match raw.to_ascii_lowercase().as_str() {
                "auto" => Some("auto".into()),
                "standin" | "stand-in" | "off" => Some("standin".into()),
                _ => raw.parse::<f64>().ok().filter(|n| (20.0..=120.0).contains(n)).map(|n| n.to_string()),
            },
            Kind::Folder => Some(raw.to_owned()),
        }
    }

    pub fn set(&self, settings: &mut GameSettings, value: String) {
        if value == self.initial {
            settings.advanced.remove(self.key);
        } else {
            settings.advanced.insert(self.key.to_owned(), value);
        }
    }
}

pub(super) fn read(entries: &[(String,String,String)], settings: &mut GameSettings, hair: bool) {
    for group in GROUPS.iter().filter(|g| (g.section=="RtxHair")==hair) {
        for field in group.fields {
            let raw = super::ini_value(entries,group.section,field.key).or_else(|| {
                if field.key=="CameraRead" {super::ini_value(entries,group.section,"UnityView")} else {None}
            });
            if let Some(value) = raw.and_then(|v|field.normalize(v)) {field.set(settings,value);}
        }
    }
}

pub(super) fn validate(settings:&GameSettings) -> Result<(),String> {
    for group in GROUPS {
        for field in group.fields {
            if field.normalize(field.value(settings)).is_none() {
                return Err(format!("Check {} in Advanced / {}.",field.label,group.title));
            }
        }
    }
    Ok(())
}

pub(super) fn changes(settings:&GameSettings, existing:&GameSettings, hair:bool) -> Vec<(&'static str,&'static str,Option<String>)> {
    let mut items=Vec::new();
    for group in GROUPS.iter().filter(|g| (g.section=="RtxHair")==hair) {
        for field in group.fields {
            let value=field.value(settings);
            if value!=field.value(existing) {
                let encoded=field.normalize(value).filter(|v|!v.is_empty());
                items.push((group.section,field.key,encoded));
            }
        }
    }
    items
}
