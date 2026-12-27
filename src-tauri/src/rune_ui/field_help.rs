use std::collections::HashMap;
use std::sync::OnceLock;
use crate::model::GameSettings;
use crate::settings::advanced;
use super::fields::{self, Control, Field, Section};

pub(super) struct Help {
    pub meaning: String,
    pub advice: String,
    search: String,
}

impl Help {
    fn new(meaning: impl Into<String>, advice: impl Into<String>) -> Self {
        let meaning = meaning.into();
        let advice = advice.into();
        let search = fields::normalize(&format!("{meaning} {advice}"));
        Self {meaning, advice, search}
    }
}

fn details() -> &'static HashMap<&'static str, Help> {
    static HELP: OnceLock<HashMap<&str, Help>> = OnceLock::new();
    HELP.get_or_init(|| {
        let mut items = HashMap::new();
        let defaults = GameSettings::default();
        for &field in fields::all() {
            let help = match field.section {
                Section::Advanced => {
                    let group = advanced::GROUPS.iter().find(|g| g.title == field.group).expect("INI section");
                    let default = if field.raw(&defaults).is_empty() {"Automatic".into()} else {field.display(&defaults)};
                    let note = match field.key {
                        "SharedVertices" => "Uses the separate RTX Hair configuration.",
                        "StreamlinePath" | "CensusDir" => "Only select a folder you trust. Clear the path to use automatic discovery.",
                        _ => "Reset Advanced to restore the original values.",
                    };
                    Help::new(format!("[{}] {} - {}.",group.section,field.key,field.label),format!("Default: {default}. {note}"))
                }
                Section::Keys if matches!(field.control, Control::Hotkey) => Help::new(shortcut(field.key),
                    "Choose a key the game does not already use, optionally with Ctrl, Alt or Shift. Mouse buttons 4 and 5 also work. Clear the shortcut to leave this action unbound."),
                _ => {
                    let (meaning, advice) = copy(field.key);
                    Help::new(meaning, advice)
                }
            };
            items.insert(field.key, help);
        }
        items.insert("mip-bias-value",Help::new("MipBias accepts values between -3 and 0.","Start near zero and reduce the value until distant surfaces look clear."));
        items
    })
}

pub(super) fn get(id: &str) -> &'static Help { &details()[id] }

pub(super) fn matches(field: &Field, query: &str) -> bool {
    get(field.key).search.contains(query) || field.key == "scene-mip" && get("mip-bias-value").search.contains(query)
}

#[test]
fn every_setting_has_searchable_help() {
    assert_eq!(details().len(), fields::all().len()+1);
    for field in fields::all() {
        let help = get(field.key);
        assert!(!help.meaning.is_empty() && !help.advice.is_empty(), "{}",field.key);
        assert_ne!(help.meaning, field.hint);
        assert!(field.matches(&fields::normalize(&help.advice)), "{}",field.key);
    }
    assert!(get("SharedVertices").meaning.starts_with("[RtxHair]"));
    assert!(get("Mode2x").meaning.contains("1 extra frame."));
    assert!(get("mip-bias-value").meaning.contains("-3"));
}

fn shortcut(key: &str) -> String {
    match key {
        "RaiseMultiplier" => "Move up one multiplier step, for example from 2x to 3x.",
        "LowerMultiplier" => "Move down one step if motion starts to look distorted.",
        "Dynamic" => "Switch to the target frame rate set in Frame generation.",
        "FollowGame" => "Return control of the multiplier to the game.",
        "Off" => "Stop adding frames without uninstalling the mod.",
        "FpsReadout" => "Show or hide the frames-per-second counter.",
        "PinPanel" => "Keep the mod panel visible while playing.",
        "DlssPresetNext" => "Try the next DLSS preset without reopening the menu.",
        "DlssPresetPrevious" => "Return to the previous DLSS preset to compare the picture.",
        "DlssPresetDefault" => "Restore the preset chosen by the game or driver.",
        _ => {
            let n = key.trim_start_matches("Mode").trim_end_matches('x').parse::<u8>().expect("fixed multiplier");
            return format!("Switch straight to {n}x. For each frame the game draws, this requests {} extra {}.", n-1, if n==2 {"frame"} else {"frames"});
        }
    }.into()
}

fn copy(key: &str) -> (&'static str, &'static str) {
    match key {
        "mode" => ("Frame generation creates pictures between the ones the game draws. This can make movement look smoother, but the game still reads your controls at its own pace.",
            "Start with Follow game. Choose Fixed to add the same number each time, or Dynamic to aim for a particular frame rate."),
        "multiplier" => ("The multiplier counts the original frame too. If the game draws 60 frames per second (FPS), 2x aims for 120 FPS and 3x aims for 180 FPS. Actual results depend on the scene and your hardware.",
            "Try 2x first. If fast movement leaves trails, or aiming feels delayed, try a lower multiplier or compare with Off."),
        "lock-refresh" => ("Your monitor refreshes a set number of times per second, measured in hertz (Hz). Dynamic mode can use that number as its goal without you entering it.",
            "Leave this on to follow the current display. Turn it off to type your own target below."),
        "custom-fps" => ("The target includes both the frames the game draws and the ones the mod creates. With a target of 120 and a game running at 60, a 2x multiplier could meet that goal.",
            "Choose a value your screen can display. This is a goal, not a guaranteed speed or a strict limit."),
        "dynamic-max" => ("Dynamic mode can raise the multiplier when the game slows down. This sets the highest ratio it can use. At Up to 3x it can add at most two pictures per original.",
            "Use Driver default to follow the NVIDIA app. Lower the maximum if you notice more trails at high multipliers."),
        "dlssg" => ("DLSS-G is NVIDIA frame generation. A, B and C are different versions of the method that builds the missing pictures. The letters are not quality levels.",
            "Leave Game / driver selected unless you are comparing an image problem. Preset C needs DLSS-G 310.9.16 or later."),
        "vsync" => ("A horizontal split can appear when the display starts showing a new frame halfway through drawing the old one. Vertical sync waits for the display to be ready.",
            "Try On if you see that split when turning the camera. If controls feel slower, compare Off. Game default leaves the choice to the game or driver."),
        "reflex" => ("The NVIDIA Reflex limiter puts a ceiling on the frame rate. This can prevent unnecessary work when the game already runs faster than the screen can show.",
            "Use 0 if you already have a limiter in the game. Dynamic mode uses its own target and ignores this number."),
        "dlss-sr" => ("Super Resolution starts with a smaller image and fills in detail using older frames. The preset chooses the method. It does not choose the starting resolution.",
            "K favors detail. J may reduce trails behind moving objects at the cost of more flicker. L is intended for Ultra Performance and M for Performance. Keep Game / driver if unsure."),
        "dlss-rr" => ("In supported games, ray tracing estimates how light moves. The estimates can look speckled. Ray Reconstruction cleans up that noise. Choosing a preset cannot turn on ray tracing by itself.",
            "D is the original model. E can use extra depth-of-field information from the game. F is newer and needs driver 580 or later. Start with Game / driver."),
        "dlss-quality" => ("Override the resolution requested by a game with built-in DLSS. Its own menu still shows the original choice.",
            "Some games update immediately. Others need a graphics change or a restart. For games without DLSS, use Scene feed instead."),
        "dlss-percent" => ("Custom sets both dimensions independently of the DLSS preset. A 3840 x 2160 output at 50% starts at 1920 x 1080.",
            "Drag the slider or enter a whole percentage from 30 to 100."),
        "dlss-low" => ("Dynamic tries a higher multiplier first. It lowers resolution if the maximum cannot reach the target or rendering falls below 24 FPS.",
            "Drag to snap to 33%, 50%, 58%, 66% or 100%. Type a number to choose an intermediate value."),
        "dlss-high" => ("As performance recovers, resolution rises before the multiplier drops. The upper limit cannot fall below 50%.",
            "Above 66%, Super Resolution presets L and M can use much more video memory."),
        "scene-enabled" => ("The mod collects depth and motion in supported 64-bit DirectX 11, DirectX 12 and Vulkan games. Vulkan and 2D games use frame generation only.",
            "On RTX, use driver 621.24 or newer. Older drivers need nvngx_dlssg.dll and nvngx_dlss.dll in RTXMFG-Streamline."),
        "scene-dlss" => ("Super Resolution rebuilds a larger picture from a smaller one. DLAA smooths jagged edges at full resolution. Both change the picture itself, separately from adding extra frames.",
            "Use DLAA if speed is already good. Try Quality if you need more speed. Turn this off to compare the original image."),
        "scene-mode" => ("DLAA uses full resolution. Quality, Balanced, Performance and Ultra Performance start with progressively fewer pixels.",
            "Dynamic shares its resolution limits and FPS target with native DLSS. Older profiles that specify game use DLAA."),
        "scene-vulkan" => ("BridgeVulkan lets Vulkan games use scene feed frame generation, including XeMFG.", "Restart after changing this. Keep upscaling set in the game."),
        "scene-game-speed" => ("GameSpeed protects the physics clock in games that tie simulation to the frame rate.",
            "The mod checks for existing game speed fixes. This is separate from the FromSoftware FPS unlock."),
        "scene-jitter" => ("The game draws each frame from a slightly different position, smaller than one pixel. Combining these samples can make fine edges, such as a fence, look more stable.",
            "Keep it on unless the picture visibly shakes. Try turning it off while looking at a stationary scene."),
        "scene-mip" => ("Games store several sizes of each surface texture. This setting changes which size the game uses. A more negative number asks for finer detail when DLSS enlarges the picture.",
            "Auto is a good starting point. Try Sharp for blurry roads or lettering. Go back to Auto if fine patterns shimmer as you move."),
        "scene-layer" => ("Depth shows what is near or far. Motion vectors show where objects moved between pictures. Vector check helps spot movement that does not line up with the scene. The grid puts these views beside the game.",
            "Use these views to investigate distorted objects or trails, then switch back to Off to play."),
        "scene-opacity" => ("This changes how much of a diagnostic layer covers the game. At 50% the image underneath is still visible. At 100% the layer covers it.",
            "Select a single layer first. The side-by-side grid always uses full opacity."),
        "scene-layer-hudless" => ("If the generator sees the colored diagnostic layer, it may try to move or blend it along with the scenery. This option gives it the game image before the layer is drawn.",
            "Keep it on when inspecting movement. It does not hide the normal game interface."),
        "scene-opti-mode" => ("OptiScaler is another mod that can enlarge a low-resolution image. Auto uses the ratio and overrides you chose there. A specific choice here applies only to the scene feed.",
            "Leave Auto selected unless this game needs a different balance between sharpness and speed."),
        "scene-upscale-only" => ("OptiScaler can both enlarge pictures and create extra ones. This option sends pictures to its upscaler without asking it for extra frames.",
            "Use it when another component already handles frame generation. Set it before launching the game."),
        "scene-motion-blur" => ("Some games deliberately smear moving objects to imitate a camera. The mod normally leaves that effect out while the scene feed is running.",
            "Turn this on if you prefer the original sense of speed. Leave it off if you want to read signs while turning."),
        "scene-taa" => ("Temporal anti-aliasing (TAA) combines recent pictures to smooth jagged edges. DLSS already does similar work, so both together can soften the image or leave trails.",
            "Leave it off first. Compare On if edges still crawl or flicker while you move."),
        "xemfg-standalone" => ("XeMFG is the experimental Intel XeSS method for making extra frames. Standalone runs it without OptiScaler. It needs Intel runtime files in the RTXMFG-XeSS folder beside the mod.",
            "Leave this off if you use NVIDIA frame generation and do not intend to test Intel XeSS."),
        "xemfg-route" => ("The swap chain is the set of images waiting to reach your display. Auto can run behind the game's own NVIDIA frame generation in DirectX 12. Takeover lets XeMFG control that queue directly.",
            "Start with Auto for a fixed multiplier. Use Swap chain takeover to try a changing multiplier when the game would otherwise use the fixed route."),
        "xemfg-frames" => ("At 3x, two extra frames can appear between original frames. In Dynamic mode this is a ceiling. Behind the game's own NVIDIA frame generation the count is fixed.",
            "Start at 2x. Increase it only if the picture stays clean during fast movement."),
        "xemfg-block-hudless" => ("A HUD is the part of the screen with menus, health bars and other controls. Some games provide a second picture without it. This switch tells XeMFG to ignore that picture on DirectX 12.",
            "Leave this off unless the game looks smooth but menus or the cursor jump. Check the same menu again after changing it."),
        "xemfg-dynamic" => ("If a scene becomes harder to draw, Intel frame generation can add more pictures to stay near the target. When the game speeds up, it can add fewer.",
            "This only works on a route with a variable multiplier. The fixed route behind DLSS-G ignores the dynamic target."),
        "xemfg-target" => ("This is the desired total number of pictures shown each second, including the ones Intel generates. Enter 0 to use the current screen refresh rate.",
            "It also supplies the limit if Use target as cap is on. A fixed route behind DLSS-G ignores this target."),
        "xemfg-rounding" => ("At 50 original frames per second, a target of 120 falls between 2x (100) and 3x (150). At most chooses 2x, At least chooses 3x, and Nearest chooses 2x in this example.",
            "Start with Nearest. At most is useful if staying under the goal matters more than reaching it."),
        "xemfg-allow1x" => ("At 1x every picture comes directly from the game. Allowing 1x lets Dynamic stop making extra pictures in simple scenes and start again in busy ones.",
            "Leave it on unless the change between 1x and 2x is distracting."),
        "xemfg-cap" => ("A target tells the mod which multiplier to pick. A cap also limits how fast frames are shown if that multiplier would take the game above the target.",
            "Use this if you want to avoid overshooting. Check for another frame limit in the game first."),
        "xemfg-flipqueue" => ("Even if the frame counter looks high, pictures arriving in bursts can feel jerky. The queue holds each batch briefly so the frames can be shown at regular intervals.",
            "Leave Auto selected first. Compare On for uneven motion or Off to try the older timing method."),
        "latency-pacing" => ("Frame pacing controls the gap between pictures. Too many pictures waiting to be shown can make a mouse movement feel late. Auto lets the graphics driver schedule them where possible.",
            "Start with Auto. If you compare On and Off, repeat the same camera movement and pay attention to both smoothness and control delay."),
        "dlss5-enable" => ("DLSS 5 processes the appearance of an existing picture. It can change textures, contrast or facial detail. It does not add pictures between frames.",
            "A compatible provider file is required. Start with one pass and compare the same scene with the effect on and off."),
        "dlss5-stage" => ("Before upscaling processes a smaller image. After upscaling works on the enlarged picture. Present applies the effect at the final handoff to the screen, where menu elements may already be visible.",
            "Use Auto first. If the effect changes text or menus, compare an earlier stage."),
        "dlss5-model" => ("A, B and C are different ways to process the picture. The letters do not rank speed or quality, and these choices are separate from the DLSS-G presets.",
            "Keep the camera still while comparing models. Pick the version you prefer before changing the intensity controls."),
        "dlss5-overall" => ("This is the strength of the whole effect. At 0 the original image shows through. At 1 the full result is used.",
            "Try 0.5 for a lighter effect, then adjust individual details only if necessary."),
        "dlss5-structure" => ("Structure changes how strongly the effect reshapes edges and fine surface detail, such as hair, stonework and foliage. A value of 1 is the normal strength.",
            "Lower it if details look etched or too sharp. Raise it gradually if surfaces look flat."),
        "dlss5-tone" => ("Tone changes the treatment of color, light and contrast separately from edges. A value of 1 keeps the normal strength.",
            "Reduce it if shadows lose detail or bright areas look washed out. Compare the same indoor and outdoor scenes."),
        "dlss5-character" => ("This lets you treat faces and skin differently from the rest of the picture. The special value -1 uses Structure intensity. Values from 0 to 2 set a separate strength.",
            "Keep -1 at first. If skin looks too sharp, try a value below the current Structure setting."),
        "dlss5-auto-scale" => ("Processing fewer pixels saves graphics work. Auto scale lets the mod vary the size of the picture it processes as the load changes.",
            "Turn it on for scenes that slow down with the effect enabled. Turn it off for a consistent resolution when comparing looks."),
        "dlss5-scale" => ("100% processes the effect at the original size. Lower values can save time but lose fine detail. Higher values ask the graphics card to process a larger image.",
            "Try 75% if the effect is too expensive. This changes the size used by the effect, not your monitor resolution."),
        "dlss5-half-rate" => ("The mod skips every other evaluation of the effect. This can reduce the work required, but the look may react less smoothly to fast changes.",
            "Try this if enabling the effect slows the game. Turn it off if you notice flicker."),
        "dlss5-passes" => ("One pass processes the picture once. A second pass starts with the result of the first, which can make the effect stronger and cost more time.",
            "Leave it at 1 for normal use. Compare with 2 before trying more. This number is unrelated to the frame multiplier."),
        "language" => ("This sets the language of the mod menu inside the game. It does not change the game dialogue, subtitles or this desktop window.",
            "Auto follows your system language where available. Pick a language if the mod menu opens in the wrong one."),
        "toggle-key" => ("Press this key while playing to show or hide the mod settings. This shortcut takes one key, without Ctrl, Alt or Shift.",
            "Choose a key the game does not use. Clear the binding to return to Backspace. Escape cancels capture."),
        "layout" => ("This scales the mod menu drawn over the game. A factor of 1.25 makes it 25% larger. A factor of 0.8 makes it 20% smaller.",
            "Leave this blank for the original size. To enlarge the desktop workspace instead, use App preferences."),
        "pinned-fps" => ("FPS means frames per second. Pinning the counter leaves it on the game screen even when the mod menu is closed.",
            "Turn this on while comparing settings. Turn it off when you want a clear view of the game."),
        "latency-monitor" => ("Latency is delay, usually measured in milliseconds. A lower number generally means frames reach the screen sooner. The mod can collect this in supported DirectX 12 and Vulkan games.",
            "Enable this if the frame rate looks good but the controls feel slow. Unavailable data does not mean zero delay."),
        "pinned-latency" => ("This keeps the latency measurement below the frame counter while the mod menu is closed. It has its own pin and requires the latency monitor.",
            "Enable the monitor first. Pin this when testing how a new multiplier affects responsiveness."),
        "show-note" => ("The mod briefly shows which action ran after you use one of its shortcuts. This is useful when you switch modes without opening the menu.",
            "Turn it off if you prefer an unobstructed view. Your shortcuts still work."),
        "fps-unlock" => ("[FromSoftware] FpsUnlock removes the built-in cap in Elden Ring and Sekiro.", "Turn this off to keep the original limit."),
        "from-cap" => ("[FromSoftware] FrameRateLimit replaces the 60 FPS cap when the unlock is enabled.", "Leave at 0 to use the display refresh rate."),
        "flip" => ("Flip metering lets the graphics driver control when each new picture appears. It can help spread generated frames evenly on NVIDIA RTX 30 cards.",
            "Inherit keeps the mod default. Leave it there on other cards. Try an override only when investigating uneven motion."),
        "gpu-name" => ("Some games decide which options to show by looking at the graphics card name. This tells the game it sees an RTX 4090. It does not change the hardware or add missing features.",
            "Leave this off unless a specific compatibility issue calls for it. Changing a name cannot fix an unsupported image format."),
        "optiscaler-ui" => ("OptiScaler can put the mod controls in its own tab. Mod default hides the separate MFG Unlocker menu when that tab is available.",
            "If both menus open together, choose the one you want to keep. This setting changes menu access, not picture quality."),
        "write-log" => ("A log is a text record of what loaded and where something failed. The desktop app can show these records after you have closed the game.",
            "Keep it on while diagnosing a problem. Restart the game to begin a new log."),
        "interval-logging" => ("A steady frame rate can still look uneven if a few frames take much longer than others. These entries show how far apart the frames arrived.",
            "Use this for stutter reports. On RTX 40 and 50 cards the mod keeps interval logging on regardless of the switch."),
        "latency-probe" => ("The probe records individual timing events in a spreadsheet-readable CSV file beside the log. It is more detailed than the on-screen latency number.",
            "Use it for a short test when asked for timing data. Turn it off afterward to avoid large files."),
        "generated-debug" => ("This is a troubleshooting view for examining the pictures the mod creates between the originals. It can help tell whether a visible error comes from frame generation.",
            "Use it briefly to check an issue such as trails behind moving objects. Switch it off before normal play."),
        _ => unreachable!("Missing explanation for {key}"),
    }
}
