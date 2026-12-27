use std::io::Read;
use std::path::PathBuf;
use serde_json::{Map,Value};
use super::{advanced,control_json,decode_text,ini_entries,ini_values,read_control,read_preferences,GameSettings,CONTROL_MAX_BYTES};

fn control(bytes:&[u8],draft:&mut GameSettings) -> Result<usize,String> {
    let source:Map<String,Value>=serde_json::from_slice(bytes.strip_prefix(&[0xef,0xbb,0xbf]).unwrap_or(bytes))
        .map_err(|e|format!("Choose a valid control JSON: {e}"))?;
    if source.contains_key("heartbeat") || source.contains_key("realFpsMilli") {
        return Err("Choose the control JSON, not the live status file.".into());
    }
    let mut merged:Map<String,Value>=serde_json::from_str(&control_json(Map::new(),draft)).map_err(|e|e.to_string())?;
    let mut matches=0;
    for (key,value) in &source {
        if matches!(key.as_str(),"version"|"vsyncChosen"|"dlssgDefaults") {continue;}
        let supported=match key.as_str() {
            "optiScalerUi"=>matches!(value.as_str(),Some("shared"|"rtxmfg"|"optiscaler")),
            "xemfgStreamline"=>matches!(value.as_u64(),Some(0|2)),
            "mode"=>matches!(value.as_str(),Some("dynamic"|"fixed"|"follow")),
            _=>match merged.get(key) {
                Some(Value::Bool(_))=>value.is_boolean(),
                Some(Value::Number(n)) if n.is_f64()=>value.is_number(),
                Some(Value::Number(_))=>value.as_u64().is_some_and(|v|u32::try_from(v).is_ok()),
                _=>false,
            }
        };
        if supported {
            matches+=1;
            merged.insert(key.clone(),value.clone());
        }
    }
    if matches==0 {return Ok(0);}
    if source.get("mode").is_some_and(|v|v=="follow") && !source.contains_key("followGame") {
        merged.insert("followGame".into(),Value::Bool(true));
    } else if !source.contains_key("mode") && source.get("followGame").is_some_and(Value::is_boolean) {
        merged.remove("mode");
    }
    if source.contains_key("dlssgPreset") {
        merged.insert("dlssgDefaults".into(),source.get("dlssgDefaults").cloned().unwrap_or(Value::from(0)));
    }
    if source.get("xemfgFrames")==Some(&Value::from(1)) && !source.contains_key("xemfgDynamic") {
        merged.insert("xemfgDynamic".into(),Value::Bool(false));
    }
    for (key,min) in [("dlssQualityPercent",30),("dlssDynamicLow",30),("dlssDynamicHigh",50)] {
        if let Some(value)=source.get(key).and_then(Value::as_u64) {
            merged.insert(key.into(),Value::from(value.clamp(min,100)));
        }
    }
    let custom=draft.dynamic_custom_target_frame_rate;
    read_control(&merged,draft);
    if draft.dynamic_lock_to_refresh_rate {draft.dynamic_custom_target_frame_rate=custom;}
    Ok(matches)
}

fn preferences(source:&str,draft:&mut GameSettings) -> usize {
    let entries=ini_entries(source);
    let known=ini_values(draft);
    let matches=entries.iter().filter(|(section,key,_)| {
        known.iter().any(|(s,k,_)|section.eq_ignore_ascii_case(s) && key.eq_ignore_ascii_case(k)) ||
        advanced::GROUPS.iter().any(|g|section.eq_ignore_ascii_case(g.section) && g.fields.iter().any(|f|key.eq_ignore_ascii_case(f.key))) ||
        matches!(section.as_str(),"fromsoftware"|"eldenring") && matches!(key.as_str(),"fpsunlock"|"frameratelimit") ||
        section=="scenefeed" && key=="unityview"
    }).count();
    read_preferences(source,draft);
    advanced::read(&entries,draft,true);
    matches
}

pub(crate) fn files(paths:&[PathBuf],mut draft:GameSettings) -> Result<(GameSettings,usize),String> {
    let mut ini=String::new();
    let mut json=false;
    let mut count=0;
    for path in paths {
        let ext=path.extension().and_then(|v|v.to_str()).unwrap_or_default().to_ascii_lowercase();
        let limit=match ext.as_str() {
            "json" if json=>return Err("Choose only one control JSON at a time.".into()),
            "json"=>CONTROL_MAX_BYTES,
            "ini"=>2_097_152,
            _=>return Err("Select a control JSON or a settings INI.".into()),
        };
        let file=std::fs::File::open(path).map_err(|e|format!("Cannot open {}: {e}",path.display()))?;
        let mut bytes=Vec::new();
        file.take(limit as u64+1).read_to_end(&mut bytes).map_err(|e|format!("Cannot read {}: {e}",path.display()))?;
        if bytes.len()>limit {return Err(format!("{} exceeds the {limit} byte limit.",path.display()));}
        if ext=="json" {
            json=true;
            count+=control(&bytes,&mut draft)?;
        } else {
            ini.push('\n');
            ini.push_str(&decode_text(&bytes).0);
        }
    }
    count+=preferences(&ini,&mut draft);
    advanced::validate(&draft)?;
    if count==0 {return Err("No supported settings were found in the selected files.".into());}
    Ok((draft,count))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sparse_quality_import_preserves_other_draft_fields() -> Result<(),String> {
        let mut draft=GameSettings{mode:"dynamic".into(),dynamic_custom_target_frame_rate:185,
            scene_feed_bridge_vulkan:false,scene_feed_game_speed:false,frame_rate_limit:125,
            dlssg_preset:2,xemfg_dynamic:true, ..GameSettings::default()};
        assert_eq!(control(br#"{"dlssQuality":6,"dlssQualityPercent":72,"unknown":true}"#,&mut draft)?,2);
        assert_eq!(preferences("[SceneFeed]\nDlssMode=dynamic\n[Dlss]\nEngineScale=off\n[RtxHair]\nSharedVertices=0",&mut draft),3);
        assert_eq!(draft.mode,"dynamic");
        assert_eq!(draft.dynamic_custom_target_frame_rate,185);
        assert_eq!(draft.dlssg_preset,2);
        assert_eq!(draft.dlss_quality,6);
        assert_eq!(draft.dlss_quality_percent,72);
        assert_eq!(draft.scene_feed_dlss_mode,"dynamic");
        assert_eq!(draft.frame_rate_limit,125);
        assert!(!draft.scene_feed_bridge_vulkan && !draft.scene_feed_game_speed && draft.xemfg_dynamic);
        assert_eq!(draft.advanced.get("SharedVertices").map(String::as_str),Some("0"));
        Ok(())
    }

    #[test]
    fn status_files_cannot_change_the_draft() {
        let mut draft=GameSettings::default();
        assert!(control(br#"{"heartbeat":1,"dlssQuality":4}"#,&mut draft).is_err());
        assert_eq!(draft,GameSettings::default());
    }
}
