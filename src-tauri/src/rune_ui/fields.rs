use std::sync::OnceLock;
use crate::model::GameSettings;
use crate::settings::advanced;

pub(super) type Options = &'static [(&'static str,&'static str)];

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(super) enum Section {
    #[default]
    Frames, Quality, Models, Scene, Xe, Look, Menu, Keys, Compatibility, Diagnostics, Advanced,
}

use Section::{Frames, Quality, Models, Scene, Xe, Look, Menu, Keys, Compatibility, Diagnostics, Advanced};

pub(super) const SECTIONS: &[(Section,&str)] = &[
    (Frames,"Frame generation"), (Quality,"DLSS quality"), (Models,"DLSS presets"),
    (Scene,"Scene feed"), (Xe,"XeMFG"), (Look,"DLSS 5"), (Menu,"In-game menu"),
    (Keys,"Keybinds"), (Compatibility,"Compatibility"), (Diagnostics,"Diagnostics"), (Advanced,"Advanced"),
];

#[derive(Clone,Copy)]
pub(super) enum Control {
    Toggle,
    Pick(Options),
    Strip(Options),
    Number { min:f32, max:f32, step:f32, unit:&'static str },
    Text,
    Hotkey,
}
use Control::{Hotkey, Number, Pick, Strip, Text, Toggle};

const fn fps(min:f32) -> Control { Number { min,max:1000.0,step:1.0,unit:"FPS" } }
const fn percent(min:f32) -> Control { Number { min,max:100.0,step:1.0,unit:"%" } }
const fn intensity(min:f32,max:f32) -> Control { Number { min,max,step:0.01,unit:"" } }
const RATE:Options=&[("1","Off (1x)"),("2","2x"),("3","3x"),("4","4x"),("5","5x"),("6","6x")];
const PACING:Options=&[("0","Auto"),("1","On"),("2","Off")];
const LANGUAGES:Options=&[
    ("auto","Auto (system)"),("en","English"),("fr-FR","French"),("ru-RU","Russian"),
    ("zh-CN","Chinese (simplified)"),("uk-UA","Ukrainian"),("it-IT","Italian"),("sv-SE","Swedish"),
    ("tr-TR","Turkish"),("vi-VN","Vietnamese"),("es-ES","Spanish"),("ko-KR","Korean"),
];

#[derive(Clone,Copy)]
enum Binding {
    Value(fn(&GameSettings)->String, fn(&mut GameSettings,&str)),
    Ini(&'static advanced::Field),
    Key(&'static str),
}

#[derive(Clone,Copy)]
pub(super) struct Field {
    pub section:Section,
    pub group:&'static str,
    pub key:&'static str,
    pub label:&'static str,
    pub hint:&'static str,
    pub control:Control,
    binding:Binding,
}

impl Field {
    pub fn mip_number(mut self) -> Self {
        self.control=intensity(-3.0,0.0);
        self.label="Custom mip bias";
        self.hint="Set a fixed texture bias for the scene feed.";
        self
    }
    pub fn raw(&self,form:&GameSettings) -> String {
        match self.binding {
            Binding::Value(read,_)=>read(form),
            Binding::Ini(field)=>field.value(form).to_owned(),
            Binding::Key(action)=>form.keybinds.get(action).cloned().unwrap_or_default(),
        }
    }

    pub fn assign(&self,form:&mut GameSettings,value:&str) {
        match self.binding {
            Binding::Value(_,write)=>write(form,value),
            Binding::Ini(field)=>if let Some(v)=field.normalize(value) {field.set(form,v);},
            Binding::Key(action)=>if value.is_empty() {form.keybinds.remove(action);} else {form.keybinds.insert(action.into(),value.into());},
        }
        match self.key {
            "scene-mip" if matches!(self.control,Number{..})=>{
                if let Ok(n)=value.parse::<f32>() {form.scene_feed_mip_bias=format!("{n:.2}");}
            }
            "dlss-low"=>form.dlss_dynamic_high=form.dlss_dynamic_high.max(form.dlss_dynamic_low),
            "dlss-high"=>form.dlss_dynamic_low=form.dlss_dynamic_low.min(form.dlss_dynamic_high),
            "xemfg-frames" if form.xemfg_frames==1=>form.xemfg_dynamic=false,
            "xemfg-dynamic" if form.xemfg_dynamic=>form.xemfg_frames=form.xemfg_frames.max(2),
            "lock-refresh"|"custom-fps"=>form.dynamic_target_frame_rate=if form.dynamic_lock_to_refresh_rate {0} else {form.dynamic_custom_target_frame_rate},
            _=>(),
        }
    }

    pub fn display(&self,form:&GameSettings) -> String {
        let raw=self.raw(form);
        match self.control {
            Toggle=>if matches!(raw.as_str(),"true"|"1") {"On".into()} else {"Off".into()},
            Pick(options)|Strip(options)=>options.iter().find(|(code,_)|*code==raw).map_or(raw,|(_,name)|(*name).into()),
            Number{unit:"FPS",..} if raw=="0"=>if self.key=="reflex" {"Off".into()} else {"Display refresh".into()},
            Number{unit:"FPS",..}=>format!("{raw} FPS"),
            Number{unit,..}=>format!("{raw}{unit}"),
            Hotkey if self.key=="toggle-key"=>if raw.is_empty() {"Backspace".into()} else {super::keys::vk_label(&raw)},
            Hotkey=>if raw.is_empty() {"Unbound".into()} else {super::keys::combo_label(&raw)},
            Text if raw.is_empty()=>"Default".into(),
            Text=>raw,
        }
    }

    pub fn valid(&self,value:&str) -> bool {
        if let Binding::Ini(field)=self.binding {return field.normalize(value).is_some();}
        match self.control {
            Number{min,max,step,..}=>value.trim().parse::<f32>().is_ok_and(|n| {
                (min..=max).contains(&n) && (step!=1.0 || value.trim().parse::<u32>().is_ok())
                && (self.key!="dlss5-character" || n == -1.0 || n>=0.0)
                && (self.key!="from-cap" || n==0.0 || n>=30.0)
            }),
            Text if self.key=="layout"=>value.is_empty() || value.parse::<f32>().is_ok_and(|n|n.is_finite() && n>0.0),
            _=>true,
        }
    }

    pub fn matches(&self,query:&str) -> bool {
        let contains=|s:&str| normalize(s).contains(query);
        let aliases=match self.key {
            "dlss-percent"=>"Custom DLSS dlssQualityPercent",
            "dlss-low"=>"dlssDynamicLow",
            "dlss-high"=>"dlssDynamicHigh",
            "custom-fps"=>"dynamicTargetFrameRate dynamicCustomTargetFrameRate",
            "lock-refresh"=>"dynamicLockToRefreshRate",
            "dynamic-max"=>"dynamicMaxMultiplier",
            "reflex"=>"reflexFrameLimitFps",
            "scene-vulkan"=>"BridgeVulkan",
            "scene-opti-mode"=>"OptiDlssMode",
            "scene-upscale-only"=>"OptiUpscaleOnly",
            "scene-mip"=>"MipBias Custom mip bias",
            "from-cap"=>"FromSoftware FrameRateLimit Elden Ring Sekiro",
            "xemfg-route"=>"xemfgStreamline",
            _=>"",
        };
        contains(aliases) || contains(self.key) || contains(self.label) || contains(self.hint) || contains(self.group)
            || SECTIONS.iter().any(|(section,title)|*section==self.section && contains(title))
            || super::field_help::matches(self,query)
            || match self.control {Pick(items)|Strip(items)=>items.iter().any(|(_,name)|contains(name)),_=>false}
    }
}

pub(super) fn normalize(s:&str) -> String {
    s.chars().filter(|c|c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

fn parse_into<T:std::str::FromStr>(target:&mut T,raw:&str) {
    if let Ok(value)=raw.parse() { *target=value; }
}

macro_rules! setting {
    ($section:ident,$group:literal,$key:literal,$label:literal,$hint:literal,$control:expr,$name:ident) => {
        Field {section:$section,group:$group,key:$key,label:$label,hint:$hint,control:$control,
            binding:Binding::Value(|f| f.$name.to_string(),|f,v|parse_into(&mut f.$name,v))}
    };
}

pub(super) fn all() -> &'static [Field] {
    static FIELDS:OnceLock<Vec<Field>>=OnceLock::new();
    FIELDS.get_or_init(|| {
        let mut fields=vec![
            setting!(Frames,"","mode","Mode","Let the game decide how many frames to add.",Strip(&[("follow","Follow game"),("fixed","Fixed"),("dynamic","Dynamic")]),mode),
            setting!(Frames,"","multiplier","Multiplier","Choose how many frames to show for each rendered frame.",Strip(RATE),multiplier),
            setting!(Frames,"","lock-refresh","Lock to refresh rate","Match the screen. A 144 Hz monitor gives a target of 144 frames per second.",Toggle,dynamic_lock_to_refresh_rate),
            setting!(Frames,"","custom-fps","Custom target FPS","Shared by Dynamic MFG and Dynamic DLSS. Includes generated frames.",fps(1.0),dynamic_custom_target_frame_rate),
            setting!(Frames,"","dynamic-max","Dynamic maximum","Limit how many extra pictures the mod may add.",Pick(&[("0","Driver default"),("2","Up to 2x"),("3","Up to 3x"),("4","Up to 4x"),("5","Up to 5x"),("6","Up to 6x")]),dynamic_max_multiplier),
            setting!(Frames,"","dlssg","DLSS-G preset","Choose how NVIDIA creates the extra frames. Start with Game / driver.",Pick(&[("0","Game / driver"),("1","A"),("2","B"),("3","C")]),dlssg_preset),
            setting!(Frames,"Frame pacing","vsync","VSync","Match updates to the screen to prevent horizontal tears.",Pick(&[("0","Game default"),("1","Off"),("2","On")]),vsync_mode),
            setting!(Frames,"Frame pacing","reflex","Reflex FPS limit","Set a frame rate ceiling. Use 0 for no extra limit.",fps(0.0),reflex_frame_limit_fps),
            setting!(Quality,"Native DLSS","dlss-quality","DLSS quality","Game leaves the resolution up to the game. Choose Custom for an exact percentage or Dynamic for a target FPS.",Pick(&[("0","Game"),("1","DLAA"),("2","Quality"),("3","Balanced"),("4","Performance"),("5","Ultra Performance"),("6","Custom"),("7","Dynamic")]),dlss_quality),
            setting!(Quality,"Native DLSS","dlss-percent","Render resolution","Percentage of output width and height. At 50%, the game renders a quarter of the pixels.",percent(30.0),dlss_quality_percent),
            setting!(Quality,"Native DLSS","dlss-low","Lowest resolution","Minimum render size. DLSS drops below Performance only as a last resort.",percent(30.0),dlss_dynamic_low),
            setting!(Quality,"Native DLSS","dlss-high","Highest resolution","Maximum render size. Ctrl+click a slider to type an exact percentage.",percent(50.0),dlss_dynamic_high),
            setting!(Models,"Super Resolution","dlss-sr","Super Resolution preset","Choose how DLSS rebuilds a sharp picture when the game draws at a lower resolution.",Strip(&[("0","Game / driver"),("10","J"),("11","K"),("12","L"),("13","M")]),dlss_sr_preset),
            setting!(Models,"Ray Reconstruction","dlss-rr","Ray Reconstruction preset","Choose how DLSS cleans up grainy lighting and reflections in games that use ray tracing.",Strip(&[("0","Game / driver"),("4","D"),("5","E"),("6","F")]),dlss_rr_preset),
            setting!(Scene,"","scene-enabled","Scene feed","Let the mod supply the pictures and motion data that DLSS needs. Restart the game after changing this.",Toggle,scene_feed_enabled),
            setting!(Scene,"","scene-dlss","DLSS Super Resolution / DLAA","Use NVIDIA processing to sharpen the picture or smooth jagged edges.",Toggle,scene_feed_dlss),
            setting!(Scene,"","scene-mode","Scene feed DLSS quality","DlssMode defaults to Performance. Choose DLAA for full resolution.",Pick(&[("dlaa","DLAA"),("quality","Quality"),("balanced","Balanced"),("performance","Performance"),("ultra_performance","Ultra Performance"),("dynamic","Dynamic")]),scene_feed_dlss_mode),
            setting!(Scene,"","scene-jitter","Sub-pixel jitter","Tiny shifts between frames help recover detail. Turn this off if the image shakes.",Toggle,scene_feed_jitter),
            setting!(Scene,"","scene-mip","Texture mip bias","Control how sharp distant surfaces look. More detail can cause flicker.",Pick(&[("auto","Auto"),("sharp","Sharp"),("off","Off"),("-0.50","-0.50"),("-1.00","-1.00"),("-1.50","-1.50"),("-2.00","-2.00"),("-3.00","-3.00"),("custom","Custom")]),scene_feed_mip_bias),
            setting!(Scene,"Layer view","scene-layer","Layer view","Show the distance or movement data the mod sees. Leave off for normal play.",Pick(&[("off","Off"),("depth","Depth"),("motion","Motion vectors"),("check","Vector check"),("grid","Depth, vectors and picture")]),scene_feed_layer_view),
            setting!(Scene,"Layer view","scene-opacity","Layer view opacity","Lower this to see more of the game behind the diagnostic image.",percent(10.0),scene_feed_layer_view_opacity),
            setting!(Scene,"Layer view","scene-layer-hudless","Keep layer view out of generated frames","Keep the diagnostic overlay still when extra frames are added.",Toggle,scene_feed_layer_view_hudless),
            setting!(Scene,"OptiScaler","scene-opti-mode","OptiScaler DLSS quality","Use this only if you also run the separate OptiScaler mod.",Pick(&[("auto","Auto"),("dlaa","DLAA"),("quality","Quality"),("balanced","Balanced"),("performance","Performance"),("ultra_performance","Ultra Performance")]),scene_feed_opti_dlss_mode),
            setting!(Scene,"OptiScaler","scene-upscale-only","OptiScaler upscaling only","Let OptiScaler resize the picture without adding extra frames. Restart after changing this.",Toggle,scene_feed_opti_upscale_only),
            setting!(Scene,"Vulkan","scene-vulkan","Vulkan bridge","Use frame generation with the game's own upscaling. Try winmm.dll or dinput8.dll. Dynamic MFG is unavailable.",Toggle,scene_feed_bridge_vulkan),
            setting!(Scene,"Game effects","scene-game-speed","Hold game at 60 FPS","Keep physics at normal speed in Fallout 4 and Skyrim. Generated frames can still take the output above 60 FPS.",Toggle,scene_feed_game_speed),
            setting!(Scene,"Game effects","scene-motion-blur","Keep game motion blur","Keep the streaks the game adds when objects or the camera move.",Toggle,scene_feed_game_motion_blur),
            setting!(Scene,"Game effects","scene-taa","Keep game temporal anti-aliasing","Keep the game smoothing edges even when DLSS already does it.",Toggle,scene_feed_game_taa),
            setting!(Xe,"","xemfg-standalone","XeMFG standalone","Use Intel frame generation without the separate OptiScaler mod.",Toggle,xemfg_standalone),
            Field {section:Xe,group:"",key:"xemfg-route",label:"Standalone route",hint:"Choose Swap chain takeover to use XeMFG's swap chain.",control:Pick(&[("auto","Auto"),("2","Swap chain takeover")]),binding:Binding::Value(|f|if f.xemfg_streamline==Some(2) {"2".into()} else {"auto".into()},|f,v|f.xemfg_streamline=(v=="2").then_some(2))},
            setting!(Xe,"","xemfg-frames","XeMFG multiplier","Off keeps upscaling running without generated frames. In Dynamic mode this is the maximum.",Pick(RATE),xemfg_frames),
            setting!(Xe,"","xemfg-block-hudless","Block Hudless","Ignore the HUD-less image if the cursor or menus move less smoothly than the game.",Toggle,xemfg_block_hudless),
            setting!(Xe,"Dynamic target","xemfg-dynamic","Dynamic","Let Intel adjust how many frames it adds as the game speeds up or slows down.",Toggle,xemfg_dynamic),
            setting!(Xe,"Dynamic target","xemfg-target","Dynamic target FPS","Choose the displayed frame rate to aim for. 0 follows your screen.",fps(0.0),xemfg_target_fps),
            setting!(Xe,"Dynamic target","xemfg-rounding","Rounding","Choose what happens if the target falls between two multipliers.",Pick(&[("0","At most"),("1","Nearest"),("2","At least")]),xemfg_rounding),
            setting!(Xe,"Dynamic target","xemfg-allow1x","Allow 1x","Stop adding frames when the game is already fast enough.",Toggle,xemfg_allow1x),
            setting!(Xe,"Dynamic target","xemfg-cap","Use target as cap","Also use the target as a speed limit.",Toggle,xemfg_target_as_cap),
            setting!(Xe,"Presentation","xemfg-flipqueue","Flip queue","Space frames evenly so motion looks steadier.",Pick(PACING),xemfg_flip_queue),
            setting!(Xe,"Presentation","latency-pacing","Latency pacing","Control when frames are sent to the screen. Start with Auto.",Pick(PACING),latency_pacing),
            setting!(Look,"","dlss5-enable","Enable DLSS 5","Change how the game looks, including surface detail, lighting and faces.",Toggle,dlss5),
            setting!(Look,"","dlss5-stage","Hook stage","Choose when the effect is added to each picture.",Pick(&[("0","Auto"),("1","Before upscaling"),("2","After upscaling"),("3","Present")]),dlss5_hook_stage),
            setting!(Look,"","dlss5-model","Model","Each model interprets the same scene differently. Compare them on a still image.",Pick(&[("0","Model A"),("1","Model B"),("2","Model C")]),dlss5_model),
            setting!(Look,"Intensity","dlss5-overall","Overall intensity","0 leaves the original image unchanged.",intensity(0.0,1.0),dlss5_overall_intensity),
            setting!(Look,"Intensity","dlss5-structure","Structure intensity","Adjust edges and fine detail.",intensity(0.0,2.0),dlss5_structure_intensity),
            setting!(Look,"Intensity","dlss5-tone","Tone intensity","Adjust color and contrast.",intensity(0.0,2.0),dlss5_tone_intensity),
            setting!(Look,"Intensity","dlss5-character","Character intensity","Use -1 to follow Structure, or 0 to 2 for faces and skin.",intensity(-1.0,2.0),dlss5_character_intensity),
            setting!(Look,"Processing","dlss5-auto-scale","Auto scale","Let the effect use a smaller picture when the graphics card is busy.",Toggle,dlss5_resolution_scale_auto),
            setting!(Look,"Processing","dlss5-scale","Resolution scale","Lower this to reduce the work your graphics card does for the effect.",Number{min:0.0,max:200.0,step:0.5,unit:"%"},dlss5_resolution_scale),
            setting!(Look,"Processing","dlss5-half-rate","Half rate","Run the effect every other time to save graphics processing time.",Toggle,dlss5_boost),
            setting!(Look,"Processing","dlss5-passes","Pass count","How many times to apply the effect to one picture. Start at 1.",Number{min:1.0,max:10.0,step:1.0,unit:""},dlss5_pass_count),
            setting!(Menu,"","language","Language","Language for the mod menu inside this game.",Pick(LANGUAGES),language),
            setting!(Menu,"","toggle-key","Menu hotkey","Press one key. Clear to restore Backspace.",Hotkey,toggle_key),
            setting!(Menu,"","layout","Layout scale","Enter a factor such as 1.25, or leave empty for the default.",Text,layout_scale),
            setting!(Menu,"Readouts","pinned-fps","Pinned FPS","Keep the frame rate visible after closing the menu.",Toggle,pinned_fps),
            setting!(Menu,"Readouts","latency-monitor","Latency monitor","Show the time it takes a frame to reach the screen, when available.",Toggle,latency_monitor),
            setting!(Menu,"Readouts","pinned-latency","Pinned latency","Keep the delay measurement visible after closing the menu.",Toggle,pinned_latency),
        ];
        for (i,(key,label)) in [("RaiseMultiplier","Raise multiplier"),("LowerMultiplier","Lower multiplier"),("Dynamic","Dynamic mode"),("FollowGame","Follow game"),("Off","Off (1x)"),("Mode2x","Fixed 2x"),("Mode3x","Fixed 3x"),("Mode4x","Fixed 4x"),("Mode5x","Fixed 5x"),("Mode6x","Fixed 6x"),("FpsReadout","FPS readout"),("PinPanel","Pin panel"),("DlssPresetNext","Next DLSS preset"),("DlssPresetPrevious","Previous DLSS preset"),("DlssPresetDefault","Default DLSS preset")].into_iter().enumerate() {
            fields.push(Field {section:Keys,group:if i<10 {"Frame generation"} else {"Overlay and presets"},key,label,hint:"",control:Hotkey,binding:Binding::Key(key)});
        }
        fields.extend([
            setting!(Keys,"Overlay and presets","show-note","Show on-screen note","Confirm shortcut changes in the game.",Toggle,show_note),
            setting!(Compatibility,"Elden Ring and Sekiro","fps-unlock","Unlock 60 FPS limit","Allow the game to render above 60 FPS. Only play Elden Ring offline with Easy Anti-Cheat off.",Toggle,fps_unlock),
            setting!(Compatibility,"Elden Ring and Sekiro","from-cap","FromSoftware frame rate limit","0 follows the display. Set 30 to 360 FPS before frame generation.",Number{min:0.0,max:360.0,step:1.0,unit:"FPS"},frame_rate_limit),
            Field {section:Compatibility,group:"",key:"flip",label:"RTX 30 flip metering",hint:"Let the driver help time frames on RTX 30 cards. Inherit uses the mod default.",control:Pick(&[("auto","Inherit"),("on","On"),("off","Off")]),binding:Binding::Value(|f|match f.rtx30_flip_metering {Some(true)=>"on",Some(false)=>"off",None=>"auto"}.into(),|f,v|f.rtx30_flip_metering=match v {"on"=>Some(true),"off"=>Some(false),_=>None})},
            setting!(Compatibility,"","gpu-name","GPU name override","Report a different graphics card name to the game.",Toggle,gpu_name_override),
            Field {section:Compatibility,group:"",key:"optiscaler-ui",label:"OptiScaler menu",hint:"Choose which menu opens if both mods are installed.",control:Pick(&[("","Mod default"),("shared","Both menus"),("rtxmfg","MFG Unlocker menu"),("optiscaler","OptiScaler tab only")]),binding:Binding::Value(|f|f.opti_scaler_ui.clone().unwrap_or_default(),|f,v|f.opti_scaler_ui=(!v.is_empty()).then(||v.to_owned()))},
            setting!(Diagnostics,"Runtime logs","write-log","Write log file","Save a record of what the mod did, starting with the next launch.",Toggle,write_log_file),
            setting!(Diagnostics,"Runtime logs","interval-logging","Interval logging","Record the time between frames to help explain stutter.",Toggle,interval_logging),
            setting!(Diagnostics,"Runtime logs","latency-probe","Latency probe","Save detailed delay measurements. The file can grow to 512 MB.",Toggle,latency_probe),
            setting!(Diagnostics,"Frame inspection","generated-debug","Generated-only debug","Isolate the extra frames to look for picture errors. Leave off for normal play.",Toggle,generated_only_debug),
        ]);
        for group in advanced::GROUPS {
            for field in group.fields {
                let control=match field.kind {
                    advanced::Kind::Toggle=>Toggle,
                    advanced::Kind::Choice(items)=>Pick(items),
                    advanced::Kind::Degrees|advanced::Kind::Folder=>Text,
                };
                fields.push(Field {section:Advanced,group:group.title,key:field.key,label:field.label,hint:field.key,control,binding:Binding::Ini(field)});
            }
        }
        fields
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_control_has_a_distinct_key_and_accepts_its_default() {
        let defaults=GameSettings::default();
        let mut keys=std::collections::BTreeSet::new();
        for field in all() {
            assert!(keys.insert(field.key),"duplicate {}",field.key);
            let raw=field.raw(&defaults);
            assert!(field.valid(&raw),"invalid default for {}",field.key);
            let mut profile=defaults.clone();
            field.assign(&mut profile,&raw);
            assert_eq!(profile,defaults,"{} changed another setting",field.key);
            if let Pick(choices)|Strip(choices)=field.control {
                for (value,caption) in choices {
                    field.assign(&mut profile,value);
                    assert_eq!(&field.display(&profile),caption,"{}: {value}",field.key);
                }
            }
        }
        assert_eq!(keys.len(),137);
    }

    #[test]
    fn linked_bounds_and_xemfg_off_follow_the_last_edit() {
        let mut form=GameSettings::default();
        let set=|form:&mut GameSettings,key:&str,value:&str| {
            let field=all().iter().find(|f|f.key==key).expect("field");
            field.assign(form,value);
        };
        set(&mut form,"dlss-low","83");
        assert_eq!(form.dlss_dynamic_high,83);
        set(&mut form,"dlss-high","55");
        assert_eq!(form.dlss_dynamic_low,55);
        set(&mut form,"xemfg-frames","1");
        set(&mut form,"xemfg-dynamic","true");
        assert_eq!(form.xemfg_frames,2);
        set(&mut form,"xemfg-frames","1");
        assert!(!form.xemfg_dynamic);
    }
}
