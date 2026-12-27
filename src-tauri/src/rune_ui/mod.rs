mod format;
mod motion;
mod picker;
mod dashboard;
mod management;
mod install_panel;
mod desk;
mod discovery;
mod sources;
mod updates;
mod assessment;
mod drafts;
mod looks;
mod library;
mod artwork;
mod sessions;
mod session_view;
mod diagnostics_state;
mod diagnostics_view;
mod bulk_state;
mod bulk_view;
mod wizard_state;
mod wizard_view;
mod fixtures;
#[allow(dead_code)]
mod icons;
mod keys;
mod notes;
mod placement;
mod prefs;
mod preferences_view;
mod profile_files;
mod fields;
mod field_help;
mod state;
mod settings_state;
mod settings_controls;
mod settings_view;
mod theme;
mod view;
mod widgets;

use rune::{App, AppSpec, ImageCache, KeyEvent, Tx, Waker};

use state::{LoadPhase, UiState};

#[cfg(onest)]
#[used]
static ONEST_LICENSE: &str = include_str!(concat!(env!("OUT_DIR"), "/OFL.txt"));

const FONTS: &[&[u8]] = &[
    #[cfg(onest)]
    include_bytes!(concat!(env!("OUT_DIR"), "/Onest[wght].ttf")),
    #[cfg(not(onest))]
    include_bytes!("../../assets/fonts/Geist.ttf"),
    include_bytes!("../../assets/fonts/JetBrainsMono.ttf"),
];

fn on_key_capture(state: &mut UiState, event: &KeyEvent, _tx: &mut Tx) -> bool {
    if state.picker.is_some() {return picker::keys(state,event,_tx);}
    if settings_state::capture_key(state, event, _tx) {
        return true;
    }
    if library::keys(state,event,_tx) {return true;}
    if event.key==rune::Key::Enter || matches!(&event.key,rune::Key::Text(t) if t==" ") {
        motion::keyboard(_tx);
    }
    let primary = event.mods.ctrl || event.mods.cmd;
    if state.tab==state::WorkspaceTab::Settings && state.panel.is_none() && state.bulk.is_none() && state.pending_intent.is_none() && state.app_update.is_none() && state.install_dialog==state::InstallDialogMode::None {
        if state.settings.editor.guide.is_some() {
            if primary && event.is_command('s') {return true;}
            if matches!(event.key,rune::Key::Escape) {wizard_state::close(state);return true;}
            if primary && event.is_command('f') {return true;}
        }
        if primary && event.is_command('f') {_tx.focus("find-setting",false);_tx.select_all_text("find-setting");return true;}
        if primary && event.is_command('s') {settings_state::save_settings(state,_tx);return true;}
        if matches!(event.key,rune::Key::Escape) {
            let editor=&mut state.settings.editor;
            if !editor.search.text.is_empty() {editor.help=None;editor.search.replace_text("");}
            else if editor.review {editor.review=false;}
            else if editor.help.take().is_none() {drafts::back(state,_tx);}
            return true;
        }
    }
    if primary && !event.mods.alt {
        if (event.is_command('k') || event.is_command('f')) && state.tab!=state::WorkspaceTab::Diagnostics && state.panel.is_none() && state.bulk.is_none()
            && state.pending_intent.is_none() && state.app_update.is_none() && state.install_dialog == state::InstallDialogMode::None {
            _tx.focus("rail-search", false);
            _tx.select_all_text("rail-search");
            return true;
        }
        if event.is_command('=') || event.is_command('+') {
            state.next_zoom(0.05);
            return true;
        }
        if event.is_command('-') {
            state.next_zoom(-0.05);
            return true;
        }
        if event.is_command('0') {
            state.set_zoom(1.0);
            return true;
        }
    }
    false
}

fn scene_loading(state: &mut UiState) {
    state.phase = LoadPhase::Loading;
    state.scan = None;
    state.games.clear();
}

fn scene_error(state: &mut UiState) {
    state.phase = LoadPhase::Error("Steam library file could not be read.".into());
}

fn scene_no_steam(state: &mut UiState) {
    state.phase = LoadPhase::Ready;
}

fn setup(state: &mut UiState, waker: Waker) {
    state.cover_cache = Some(ImageCache::new(waker));
}

pub fn run() {
    let _ = rune::set_app_icon(include_bytes!("../../icons/icon.png").to_vec());
    crate::appupdate::cleanup_old();
    let saved_placement = placement::load();
    let mut spec = AppSpec::new(
        "MFG Unlocker GUI",
        (1200.0, 780.0),
        || UiState::new(None),
        view::view,
    );
    spec.min_size = Some((960.0, 620.0));
    spec.fonts = FONTS;
    spec.families = (if cfg!(onest) {"Onest"} else {"Geist"}, "JetBrains Mono");
    spec.setup = Some(setup);
    spec.poll = Some(state::poll);
    spec.scenes = &[
        ("loading", scene_loading),
        ("scanning", fixtures::scene_scanning),
        ("refreshing", fixtures::scene_refreshing),
        ("error", scene_error),
        ("empty", scene_no_steam),
        ("populated", fixtures::scene_populated),
        ("workbench", fixtures::scene_workbench),
        ("large-library",fixtures::scene_large_library),
        ("updating",fixtures::scene_updating),
        ("notices",fixtures::scene_notices),
        ("launch-review", fixtures::scene_launch),
        ("failed-session", fixtures::scene_failure),
        ("update-available", fixtures::scene_update_available),
        ("updates",fixtures::scene_updates),
        ("package-error",fixtures::scene_package_error),
        ("application",fixtures::scene_application),
        ("install-replace", fixtures::scene_install_replace),
        ("install-undo", fixtures::scene_install_undo),
        ("install-restore", fixtures::scene_restore),
        ("install-switch", fixtures::scene_switch),
        ("install-progress", fixtures::scene_install_progress),
        ("install-failure", fixtures::scene_install_failure),
        ("installed", fixtures::scene_installed),
        ("proxy-menu", fixtures::scene_proxy_menu),
        ("manage", fixtures::scene_manage),
        ("programs", fixtures::scene_programs),
        ("game-files", fixtures::scene_files),
        ("settings", fixtures::scene_filtered),
        ("quality", fixtures::scene_quality),
        ("setting-help", fixtures::scene_help),
        ("leave-settings",fixtures::scene_leave_settings),
        ("advanced", fixtures::scene_advanced),
        ("dlss5", fixtures::scene_dlss5),
        ("saved-looks",fixtures::scene_looks),
        ("mod-import",fixtures::scene_mod_import),
        ("library-filters",fixtures::scene_filters),
        ("marking",fixtures::scene_marking),
        ("preferences",fixtures::scene_preferences),
        ("assessment",fixtures::scene_assessment),
        ("add-game",fixtures::scene_add_game),
        ("discovery",fixtures::scene_discovery),
        ("steam-review",fixtures::scene_steam_review),
        ("refresh-progress",fixtures::scene_refresh_progress),
        ("refresh-error",fixtures::scene_refresh_error),
        ("components",fixtures::scene_components),
        ("reports",fixtures::scene_reports),
        ("hardware",fixtures::scene_hardware),
        ("controls",fixtures::scene_controls),
        ("zoom-preview",fixtures::scene_zoom),
        ("diagnostics", fixtures::scene_diagnostics),
        ("latency",fixtures::scene_latency),
        ("runtime",fixtures::scene_runtime),
        ("run-details",fixtures::scene_details),
        ("run", fixtures::scene_run),
        ("bulk-install", fixtures::scene_bulk_install),
        ("bulk-results", fixtures::scene_bulk_results),
        ("bulk-progress", fixtures::scene_bulk_progress),
        ("bulk-uninstall", fixtures::scene_bulk_uninstall),
        ("app-update", fixtures::scene_app_update),
        ("wizard", fixtures::scene_wizard),
        ("wizard-summary", fixtures::scene_wizard_summary),
        ("compact", fixtures::scene_compact),
        ("compact-settings", fixtures::scene_compact_settings),
        ("compact-wizard", fixtures::scene_compact_wizard),
        ("scene-feed", fixtures::scene_scene_feed),
        ("ea-wrc", fixtures::scene_ea_wrc),
        ("scene-feed-settings", fixtures::scene_scene_feed_settings),
    ];

    let mut app = App::new(spec)
        .titlebar(rune::Titlebar::new(60.0))
        .strict_keys(true)
        .on_key_capture(on_key_capture)
        .on_focus(settings_state::on_window_focus)
        .on_placement(placement::on_placement);
    app = match saved_placement {
        Some(placement) => app.window_placement(placement),
        None => app.centered(),
    };
    let init_handle = app.handle();
    let ready_handle = app.handle();
    app.init(move || UiState::new(Some(init_handle.clone())))
        .on_ready(move |_| {
            ready_handle.update(|s: &mut UiState, tx: &mut Tx| {
                tx.instant();
                state::start_scan(s, false);
            });
        })
        .run();
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Key, Mods, PhysicalInput, PhysicalKeyCode, Runtime};

    fn runtime(scene: fn(&mut UiState)) -> Runtime<UiState> {
        let mut initial = UiState::new(None);
        scene(&mut initial);
        let mut rt = Runtime::new(
            initial,
            view::view,
            (1200.0, 780.0),
            Env::new(true, 1.0),
        )
        .strict_keys(true);
        rt.hooks.on_key_capture = Some(on_key_capture);
        rt.hooks.on_focus = Some(settings_state::on_window_focus);
        rt.frame(0.0);
        rt
    }

    fn pick(rt:&mut Runtime<UiState>,id:&str) {
        rt.frame(0.0);
        assert!(rt.popup_menu().is_none());
        let p=rt.state.picker.as_ref().expect("workbench picker");
        let index=p.menu.entries().iter().position(|e|matches!(e,rune::PopupEntry::Item(item) if item.id()==id)).unwrap();
        let key=p.key(index);
        rt.click(&key);
        assert!(rt.state.picker.is_none());
    }

    fn reveal(rt: &mut Runtime<UiState>, key: &str) {
        rt.update(|_, tx| tx.scroll_key_to(key, 60.0));
        rt.frame(0.0);
        rt.frame(0.0);
    }

    #[test]
    fn changing_sections_fades_the_new_fields_in_place() {
        let mut rt=runtime(fixtures::scene_filtered);
        let (x,y)=rt.find("section-Quality").unwrap();
        rt.pointer_down(x,y);rt.pointer_up(x,y);rt.frame(0.0);
        let field=|rt:&Runtime<UiState>|rt.elements().iter()
            .find(|e|!e.exiting && e.key.as_deref().is_some_and(|k|k.starts_with("group-Quality-")))
            .map(|e|(e.rect,e.opacity*e.layer_opacity)).unwrap();
        let (rect,alpha)=field(&rt);
        assert!((alpha-0.38).abs()<0.01,"{alpha}");
        for _ in 0..10 {rt.frame(1.0/60.0);}
        let (during,opacity)=field(&rt);
        assert!(opacity>alpha && opacity<1.0);
        assert_eq!(rect,during);
        for _ in 0..31 {rt.frame(1.0/60.0);}
        assert_eq!(field(&rt),(rect,1.0));
    }

    #[test]
    fn editor_dynamic_slider_snaps_but_exact_entry_and_keys_do_not() {
        let mut rt=runtime(fixtures::scene_filtered);
        rt.click("section-Quality");
        rt.frame(0.0);
        rt.click("settings-dlss-quality");
        pick(&mut rt,"7");
        rt.frame(0.0);
        let [x,y,w,h]=rt.elements().iter().find(|e|e.key.as_deref()==Some("slider-dlss-low")).unwrap().rect;
        let pos=x+w*29.0/70.0;
        rt.pointer_down(pos,y+h/2.0);
        rt.pointer_up(pos,y+h/2.0);
        rt.frame(0.0);
        assert_eq!(rt.state.settings.form.as_ref().unwrap().dlss_dynamic_low,58);
        rt.update(|_,tx|tx.focus("slider-dlss-low",false));
        rt.frame(0.0);
        rt.key(KeyEvent{key:Key::Right,mods:Mods::default()});
        rt.frame(0.0);
        assert_eq!(rt.state.settings.form.as_ref().unwrap().dlss_dynamic_low,59);
        edit_value(&mut rt,"input-dlss-low","83");
        assert_eq!(rt.state.settings.editor.inputs["dlss-high"].text,"83");
        edit_value(&mut rt,"input-dlss-high","51");
        assert_eq!(rt.state.settings.editor.inputs["dlss-low"].text,"51");
        rt.click("reset-section");
        rt.frame(0.0);
        assert!(!rt.state.settings.dirty());
    }

    fn edit_value(rt:&mut Runtime<UiState>,key:&str,value:&str) {
        rt.update(|_,tx|tx.focus(key.to_owned(),false));
        rt.frame(0.0);
        rt.key(KeyEvent{key:Key::Text("a".into()),mods:Mods{ctrl:true,..Mods::default()}});
        rt.paste(value);
        rt.frame(0.0);
        rt.update(|s,_|{s.settings.sync_form_from_buffers();});
        rt.frame(0.0);
    }

    #[test]
    fn compact_help_reveals_the_explanation_above_the_footer() {
        let mut state = UiState::new(None);
        fixtures::scene_quality(&mut state);
        let mut rt = Runtime::new(state,view::view,(960.0,620.0),Env::new(true,1.0)).strict_keys(true);
        rt.frame(0.0);
        rt.click("help-dlss-low");
        for _ in 0..3 {rt.frame(1.0 / 60.0);}
        let elements = rt.elements();
        let bounds = |key| elements.iter().find(|e| !e.exiting && e.key.as_deref()==Some(key)).unwrap().rect;
        let detail = bounds("explanation-dlss-low");
        let footer = bounds("settings-footer");
        assert!(detail[1]+detail[3] <= footer[1], "help {detail:?}, footer {footer:?}");
        assert!(bounds("help-dlss-low")[1] >= 205.0);
    }

    #[test]
    fn explanations_are_searchable_without_hints_and_leave_drafts_alone() {
        let mut rt = runtime(fixtures::scene_quality);
        let before = rt.state.settings.form.clone();
        rt.state.prefs.hints = false;
        rt.frame(0.0);
        rt.click("help-dlss-low");
        rt.frame(0.0);
        assert!(rt.elements().iter().any(|e|e.key.as_deref()==Some("explanation-dlss-low")));
        assert!(rt.elements().iter().any(|e|e.text.as_deref().is_some_and(|t|t.contains("intermediate value"))));
        rt.click("help-dlss-quality");
        rt.frame(0.0);
        assert_eq!(rt.state.settings.editor.help,Some("dlss-quality"));
        let open: Vec<_> = rt.elements().into_iter().filter(|e| !e.exiting)
            .filter_map(|e| e.key).filter(|key| key.starts_with("explanation-")).collect();
        assert_eq!(open, ["explanation-dlss-quality"]);
        rt.key(KeyEvent {key: Key::Escape, mods: Mods::default()});
        rt.frame(0.0);
        assert_eq!(rt.state.settings.editor.help,None);
        edit_value(&mut rt,"find-setting","blurry roads");
        rt.click("help-scene-mip");
        rt.frame(0.0);
        assert!(rt.elements().iter().any(|e|e.text.as_deref().is_some_and(|t|t.contains("blurry roads"))));
        edit_value(&mut rt,"find-setting","start near zero");
        assert_eq!(rt.state.settings.editor.help,None);
        assert!(rt.elements().iter().any(|e|e.key.as_deref()==Some("input-scene-mip") && e.disabled));
        assert!(rt.elements().iter().any(|e|e.text.as_deref()==Some("Choose Custom in Texture mip bias to edit this.")));
        assert_eq!(rt.state.settings.form,before);
    }

    #[test]
    fn editor_review_can_reopen_hidden_invalid_values() {
        let mut rt=runtime(fixtures::scene_quality);
        let before=rt.state.settings.saved.clone();
        edit_value(&mut rt,"input-dlss-high","49");
        assert!(rt.state.settings.editor.invalid.contains("dlss-high"));
        rt.click("settings-dlss-quality");
        pick(&mut rt,"6");
        rt.frame(0.0);
        rt.click("settings-save");
        rt.frame(0.0);
        assert_eq!(rt.state.settings.saved,before);
        rt.click("settings-review");
        rt.frame(0.0);
        rt.click("review-dlss-high");
        rt.frame(0.0);
        assert!(!rt.state.settings.editor.review);
        edit_value(&mut rt,"input-dlss-high","65");
        assert!(rt.state.settings.editor.invalid.is_empty());
        rt.click("settings-revert");
        rt.frame(0.0);
        assert_eq!(rt.state.settings.form,before);
    }

    #[test]
    fn editor_compact_navigation_and_custom_texture_bias() {
        let mut rt=compact_dialog_scene(fixtures::scene_filtered);
        assert!((rt.state.zoom_limit-620.0/450.0).abs()<0.001);
        assert!(rt.elements().iter().any(|e|e.key.as_deref()==Some("rail-search")));
        rt.set_viewport((960.0,800.0),1.0);
        for _ in 0..4 {rt.frame(0.0);}
        assert_eq!(rt.state.zoom_limit,1.75);
        assert!(!rt.elements().iter().any(|e|e.key.as_deref()==Some("rail-search")));
        rt.click("section-jump");
        pick(&mut rt,"Scene feed");
        rt.frame(0.0);
        assert_eq!(rt.state.settings.editor.section,fields::Section::Scene);
        let mut rt=runtime(fixtures::scene_scene_feed_settings);
        reveal(&mut rt,"settings-scene-mip");
        rt.click("settings-scene-mip");
        pick(&mut rt,"custom");
        rt.frame(0.0);
        reveal(&mut rt,"input-scene-mip");
        edit_value(&mut rt,"input-scene-mip","-1.7");
        assert_eq!(rt.state.settings.form.as_ref().unwrap().scene_feed_mip_bias,"-1.70");
        edit_value(&mut rt,"find-setting","BridgeVulkan");
        assert!(rt.elements().iter().any(|e|e.key.as_deref()==Some("settings-scene-vulkan-switch")));
        assert!(!rt.elements().iter().any(|e|e.key.as_deref()==Some("settings-scene-mip")));
    }

    #[test]
    fn chart_keys_inspect_measured_samples() {
        let mut rt=runtime(fixtures::scene_workbench);
        rt.update(|_,tx|tx.focus("session-chart",false));
        rt.frame(0.0);
        for (key,index) in [(Key::Home,0),(Key::Right,1),(Key::Left,0)] {
            rt.key(KeyEvent {key,mods:Mods::default()});
            rt.frame(0.0);
            assert_eq!(rt.state.sessions.cursor,Some(index));
        }
    }

    #[test]
    fn live_trend_is_scoped_to_distinct_fresh_heartbeats() {
        let mut s=UiState::new(None);
        fixtures::scene_diagnostics(&mut s);
        let mut status=fixtures::sample_status();
        for _ in 0..40 {
            status.heartbeat+=2;
            s.diag.observe(status.clone());
            s.diag.observe(status.clone());
        }
        assert_eq!(s.diag.trend.len(),30);
        assert_eq!(s.diag.trend[0].0,status.heartbeat-58);
        status.pid+=1;
        s.diag.observe(status.clone());
        assert_eq!(s.diag.trend.len(),1);
        status.age_seconds=45;
        s.diag.observe(status.clone());
        assert!(s.diag.trend.is_empty());
        status.protocol_version=40;
        status.age_seconds=5;
        s.diag.observe(status.clone());
        assert!(s.diag.trend.is_empty());
        status.age_seconds=4;
        s.diag.observe(status);
        assert_eq!(s.diag.trend.len(),1);
        diagnostics_state::disconnect(&mut s);
        assert!(s.diag.trend.is_empty());
        assert!(s.diag.status.is_none());
    }

    #[test]
    fn stale_status_hides_trend_and_missing_timings_are_not_zero() {
        let mut rt=runtime(fixtures::scene_diagnostics);
        assert!(rt.elements().iter().any(|e|e.key.as_deref()==Some("live-trend")));
        rt.update(|s,_| {
            let mut status=fixtures::sample_status();
            status.age_seconds=92;
            status.reported=Some(["latencyState".into(),"latencyMeanUs".into()].into_iter().collect());
            s.diag.observe(status);
        });
        rt.frame(0.0);
        assert!(!rt.elements().iter().any(|e|!e.exiting && e.key.as_deref()==Some("live-trend")));
        rt.click("diag-Latency");rt.frame(0.0);
        let items=rt.elements();
        assert_eq!(items.iter().filter(|e|e.text.as_deref()==Some("Not measured")).count(),5);
        assert!(items.iter().any(|e|e.text.as_deref()==Some("Last measurements")));
        assert!(items.iter().any(|e|e.text.as_deref()==Some("14.2 ms")));
    }

    #[test]
    fn recorded_details_and_return_to_mod_keep_the_staged_proxy() {
        let mut rt=runtime(fixtures::scene_manage);
        rt.state.dll_name="version.dll".into();
        reveal(&mut rt,"install-session");
        rt.click("install-session");rt.frame(0.0);
        rt.click("diag-Details");rt.frame(0.0);
        assert!(rt.elements().iter().any(|e|e.text.as_deref()==Some("Example averages")));
        rt.click("diag-back");rt.frame(0.0);
        assert_eq!(rt.state.panel,Some(state::Panel::Install));
        assert_eq!(rt.state.dll_name,"version.dll");
    }

    #[test]
    fn diagnostics_tabs_search_and_close_without_changing_the_profile() {
        let mut rt=runtime(fixtures::scene_diagnostics);
        let saved=rt.state.settings.saved.clone();
        for key in ["diag-Runtime","diag-Latency","diag-Logs"] {
            rt.click(key);
            rt.frame(0.0);
        }
        rt.update(|s,_|s.diag.search.replace_text("TARGET"));
        rt.frame(0.0);
        assert!(rt.elements().iter().any(|e|e.text.as_deref()==Some("1 of 5 lines")));
        rt.click("diag-close");
        rt.frame(0.0);
        assert_eq!(rt.state.tab,state::WorkspaceTab::Overview);
        assert_eq!(rt.state.settings.saved,saved);
    }

    #[test]
    fn launch_reviews_the_saved_profile_and_never_starts_fixture_games() {
        let mut rt = runtime(fixtures::scene_failure);
        rt.click("game-launch");
        rt.frame(0.0);
        assert_eq!(rt.state.panel, Some(state::Panel::Launch));
        rt.click("launch-confirm");
        rt.frame(0.0);
        assert!(!rt.state.launching);
        rt.click("launch-failure");
        rt.frame(0.0);
        assert_eq!(rt.state.panel, None);
        assert_eq!(rt.state.tab, state::WorkspaceTab::Diagnostics);
        let mut rt = runtime(fixtures::scene_workbench);
        rt.state.games[0].exe_path = Some("bin\\GameLauncher.exe".into());
        management::review_launch(&mut rt.state);
        assert_eq!(rt.state.panel, Some(state::Panel::Executable));
    }

    #[test]
    fn failed_session_reaches_issues_and_report_actions() {
        let mut rt=runtime(fixtures::scene_failure);
        rt.click("filter-issues");
        rt.frame(0.0);
        assert_eq!(rt.state.visible_games().len(),1);
        assert!(rt.elements().iter().any(|e|e.key.as_deref()==Some("copy-run")));
        rt.click("review-files");
        rt.frame(0.0);
        assert_eq!(rt.state.tab,state::WorkspaceTab::Diagnostics);
        rt.click("diag-Excerpt");
        rt.frame(0.0);
        assert!(rt.elements().iter().any(|e|e.text.as_deref().is_some_and(|t|t.contains("0x80070057"))));
    }

    #[test]
    fn trace_runs_once_per_selection_and_respects_reduced_motion() {
        let mut rt=runtime(fixtures::scene_workbench);
        rt.frame(0.0);
        assert!(rt.state.reveal.chart_visible[0]);
        let tick=|rt:&mut Runtime<UiState>,now|rt.update(move |s,tx|{motion::animate(s,now,tx);});
        tick(&mut rt,0.0);
        tick(&mut rt,0.04);
        assert!(rt.state.reveal.trace(false,0.0)>0.0);
        assert_eq!(rt.state.reveal.trace(false,0.06),0.0);
        tick(&mut rt,0.4);
        let progress=rt.state.reveal.trace(false,0.0);
        assert!(progress>0.5 && progress<1.0);
        rt.update(|s,_| {
            let run=s.sessions.runs.get_mut(s.selected_id.as_ref().unwrap()).unwrap();
            let mut last=*run.readings.last().unwrap();
            last.time+=1;
            run.readings.push(last);
        });
        tick(&mut rt,0.5);
        assert!(rt.state.reveal.trace(false,0.0)>progress);
        tick(&mut rt,1.0);
        assert_eq!(rt.state.reveal.trace(false,0.06),1.0);
        rt.update(|s,_|{s.tab=state::WorkspaceTab::Diagnostics;s.diag.page=diagnostics_state::Page::Overview;});
        tick(&mut rt,1.1);
        assert_eq!(rt.state.reveal.trace(true,0.0),0.0);
        assert_eq!(rt.state.reveal.trace(false,0.0),1.0);
        rt.update(|s,_|s.prefs.still=true);
        tick(&mut rt,1.2);
        assert_eq!(rt.state.reveal.trace(true,0.06),1.0);
        rt.update(|s,_|{s.prefs.still=false;s.tab=state::WorkspaceTab::Overview;});
        tick(&mut rt,1.3);
        assert_eq!(rt.state.reveal.trace(false,0.0),1.0);
    }

    #[test]
    fn press_light_follows_pointer_without_taking_clicks() {
        let mut rt=runtime(fixtures::scene_populated);
        let [x,y,w,h]=rt.elements().iter().find(|e|e.key.as_deref()==Some("mode-dynamic")).unwrap().rect;
        let alpha=|rt:&Runtime<UiState>|rt.elements().iter().find(|e|!e.exiting && e.key.as_deref()==Some("button-light-0"))
            .map(|e|e.opacity*e.layer_opacity).unwrap();
        let px=x+w*0.25;
        let py=y+h*0.75;
        rt.pointer_down(px,py);rt.frame(0.0);
        let [u,v]=rt.state.light.as_ref().unwrap().center;
        assert!((u-0.25).abs()<0.01 && (v-0.75).abs()<0.01,"{u}, {v}");
        assert!((alpha(&rt)-0.85).abs()<0.01);
        for _ in 0..33 {rt.frame(1.0/60.0);}
        assert_eq!(alpha(&rt),0.0);
        rt.pointer_up(px,py);rt.frame(0.0);
        assert_eq!(rt.state.settings.saved.as_ref().unwrap().mode,"dynamic");
        rt.update(|_,tx|tx.focus("mode-fixed",false));rt.frame(0.0);
        rt.key(KeyEvent{key:Key::Enter,mods:Mods::default()});rt.frame(0.0);
        assert_eq!(rt.state.light.as_ref().unwrap().center,[0.5,0.5]);
        assert_eq!(rt.state.settings.saved.as_ref().unwrap().mode,"fixed");
        rt.update(|s,_|{s.prefs.still=true;s.light=None;});rt.frame(0.0);
        rt.pointer_down(px,py);rt.frame(0.0);
        assert!(rt.state.light.is_none());
        rt.pointer_up(px,py);rt.frame(0.0);
        let mut rt=runtime(fixtures::scene_diagnostics);
        let (x,y)=rt.find("diag-Runtime").unwrap();
        rt.pointer_down(x,y);rt.frame(0.0);
        assert!(alpha(&rt)>0.8);
        rt.pointer_up(x,y);rt.frame(0.0);
        assert_eq!(rt.state.diag.page,diagnostics_state::Page::Runtime);
    }

    #[test]
    fn selection_and_mode_changes_keep_geometry_fixed_while_they_light_up() {
        let mut rt=runtime(fixtures::scene_populated);
        let sample=|rt:&Runtime<UiState>,key:&str|rt.elements().iter().find(|e|!e.exiting && e.key.as_deref()==Some(key))
            .map(|e|(e.rect,e.opacity*e.layer_opacity)).unwrap_or_else(||panic!("missing {key}"));
        let click=|rt:&mut Runtime<UiState>,key:&str| {
            let (x,y)=rt.find(key).unwrap();
            rt.pointer_down(x,y);rt.pointer_up(x,y);rt.frame(0.0);
        };
        let footer=sample(&rt,"tab-Settings").0;
        click(&mut rt,"mode-dynamic");
        let start=sample(&rt,"mode-targets");
        assert!((start.1-0.24).abs()<0.01,"{start:?}");
        for _ in 0..37 {rt.frame(1.0/60.0);}
        assert_eq!(sample(&rt,"mode-targets"),(start.0,1.0));
        assert_eq!(sample(&rt,"tab-Settings").0,footer);
        click(&mut rt,"target");
        let menu=sample(&rt,"picker-menu");
        assert!((menu.1-0.42).abs()<0.01,"{menu:?}");
        for _ in 0..33 {rt.frame(1.0/60.0);}
        click(&mut rt,"pick-target-4");
        let value=sample(&rt,"value-target-144 FPS");
        assert!((value.1-0.4).abs()<0.01,"{value:?}");
        for _ in 0..35 {rt.frame(1.0/60.0);}
        assert_eq!(sample(&rt,"value-target-144 FPS"),(value.0,1.0));
        let other=rt.state.games[1].id.clone();
        click(&mut rt,&format!("game-row-{other}"));
        let hero=format!("identity-{other}");
        let results=format!("results-{other}");
        let initial=sample(&rt,&hero);
        let session=sample(&rt,&results);
        assert!((initial.1-0.52).abs()<0.01,"{initial:?}");
        for _ in 0..40 {rt.frame(1.0/60.0);}
        assert_eq!(sample(&rt,&hero),(initial.0,1.0));
        assert_eq!(sample(&rt,&results),(session.0,1.0));
    }

    #[test]
    fn stationary_control_motion() {
        let mut rt=runtime(fixtures::scene_populated);
        let sample=|rt:&Runtime<UiState>, key:&str| {
            let elements=rt.elements();
            let e=elements.iter().find(|e| !e.exiting && e.key.as_deref()==Some(key)).unwrap();
            (e.rect,e.opacity*e.layer_opacity)
        };
        let left=sample(&rt,"off-dot").0;
        let right=sample(&rt,"on-dot").0;
        rt.click("rate-5");
        rt.frame(0.0);
        for i in 1..=60 {
            rt.frame(1.0/60.0);
            if i==6 {
                assert!(sample(&rt,"mark-0").1>0.5);
                assert_eq!(sample(&rt,"mark-4").1,0.0);
            }
        }
        assert_eq!(sample(&rt,"mark-4").1,0.0);
        rt.click("enabled");
        rt.frame(0.0);
        for i in 1..=36 {
            rt.frame(1.0/60.0);
            let (a,opacity)=sample(&rt,"off-dot");
            assert_eq!(a,left);
            assert_eq!(sample(&rt,"on-dot").0,right);
            if i==5 {assert!(opacity>0.0 && opacity<1.0,"{opacity}");}
        }
        assert_eq!(sample(&rt,"off-dot").1,1.0);
        rt.update(|s,_|s.prefs.still=true);
        rt.frame(0.0);
        rt.click("enabled");rt.frame(0.0);
        assert_eq!(sample(&rt,"on-dot").1,1.0);
        rt.click("rate-4");rt.frame(0.0);
        assert!(rt.state.marks.is_none());
    }

    #[test]
    fn quick_controls_hold_their_positions_and_keep_the_selected_rate() {
        let mut rt=runtime(fixtures::scene_populated);
        let bounds=|rt:&Runtime<UiState>| rt.elements().iter().find(|e|e.key.as_deref()==Some("tab-Settings")).unwrap().rect;
        let original=bounds(&rt);
        rt.click("rate-5");
        rt.frame(0.0);
        assert_eq!(rt.state.settings.saved.as_ref().unwrap().multiplier,5);
        rt.click("enabled");
        rt.frame(0.0);
        assert_eq!(rt.state.settings.saved.as_ref().unwrap().multiplier,1);
        assert_eq!(original,bounds(&rt));
        rt.click("enabled");
        rt.frame(0.0);
        assert_eq!(rt.state.settings.saved.as_ref().unwrap().multiplier,5);
        rt.click("mode-dynamic");
        rt.frame(0.0);
        assert_eq!(original,bounds(&rt));
        rt.click("target");
        pick(&mut rt,"144");
        rt.frame(0.0);
        let form=rt.state.settings.saved.as_ref().unwrap();
        assert_eq!(form.dynamic_custom_target_frame_rate,144);
        assert!(!form.dynamic_lock_to_refresh_rate);
        rt.click("tab-Settings");
        rt.frame(0.0);
        assert_eq!(rt.state.tab,state::WorkspaceTab::Settings);
        rt.click("return");
        rt.frame(0.0);
        assert_eq!(rt.state.tab,state::WorkspaceTab::Overview);
    }

    #[test]
    fn populated_scene_has_a_selected_game_and_settings_form() {
        let rt = runtime(fixtures::scene_filtered);
        assert_eq!(rt.state.games.len(), 4);
        assert!(rt.state.selected_game().is_some());
        assert!(rt.state.settings.form.is_some());
        let tree = rt.accessibility_tree();
        assert!(tree.nodes.iter().any(|(_, node)| node.label() == Some("Fixed")));
    }

    #[test]
    fn both_dashboard_columns_fit_at_the_minimum_window_size() {
        for scene in [fixtures::scene_workbench as fn(&mut UiState), fixtures::scene_failure] {
            for (w,h) in [(901.0,620.0),(960.0,620.0),(1080.0,700.0),(1280.0,800.0)] {
                let mut initial=UiState::new(None);
                scene(&mut initial);
                let mut rt=Runtime::new(initial,view::view,(w,h),Env::new(true,1.0)).strict_keys(true);
                rt.frame(0.0);
                let elements=rt.elements();
                let bounds=|key| elements.iter().find(|e|e.key.as_deref()==Some(key)).unwrap().rect;
                let [left,top,width,height]=bounds("tuning");
                let [right,y,_,_]=bounds("session");
                assert_eq!(top,y);
                assert!(left+width<right);
                let [_,start,_,space]=bounds("overview-scroll");
                assert!(top+height<=start+space,"{w}x{h}: {top} + {height} exceeds {start} + {space}");
                let inspect=bounds("review-files");
                let live=bounds("tab-Diagnostics");
                assert!(live[0]+live[2]<=w);
                if elements.iter().any(|e|e.key.as_deref()==Some("copy-run")) {
                    let copy=bounds("copy-run");
                    assert!(inspect[0]+inspect[2]<=copy[0] && copy[0]+copy[2]<=live[0]);
                } else {
                    let chart=bounds("session-chart");
                    assert!(chart[1]+chart[3]<live[1]);
                }
            }
        }
    }

    #[test]
    fn preferences_keep_even_margins_around_content_and_close_button() {
        let rt=compact_dialog_scene(fixtures::scene_preferences);
        let elements=rt.elements();
        let bounds=|key|elements.iter().find(|e|e.key.as_deref()==Some(key)).unwrap().rect;
        let [x,y,w,_]=bounds("preferences-dialog");
        let close=bounds("panel-close");
        let body=bounds("prefs-body");
        let content=bounds("prefs-content");
        // Preferences counter-scales the workspace zoom so the dialog stays 630 points wide.
        for margin in [close[1]-y,x+w-close[0]-close[2],body[0]-x,body[1]-content[1],x+w-body[0]-body[2]] {
            assert!((margin*630.0/w-20.0).abs()<0.01,"{margin} at width {w}");
        }
    }

    #[test]
    fn manage_header_uses_equal_outer_insets_at_every_size() {
        for scene in [fixtures::scene_manage as fn(&mut UiState), fixtures::scene_programs, fixtures::scene_files] {
          for size in [(1280.0,800.0),(960.0,540.0),(620.0,510.0)] {
            let mut initial = UiState::new(None);
            scene(&mut initial);
            let mut rt = Runtime::new(initial, view::view, size, Env::new(true,1.0)).strict_keys(true);
            rt.frame(0.0);
            let elements = rt.elements();
            let bounds = |key| elements.iter().find(|e| e.key.as_deref() == Some(key)).unwrap().rect;
            let [x,y,w,h] = bounds("mod-header");
            let caption = bounds("mod-caption");
            let title = bounds("mod-title");
            let meta = bounds("mod-meta");
            let close = bounds("panel-close");
            assert_eq!(caption[0], title[0]);
            assert_eq!(title[0], meta[0]);
            assert_eq!(title[1] - caption[1] - caption[3], 11.0);
            assert_eq!(meta[1] - title[1] - title[3], 7.0);
            let inset = if w < 640.0 {20.0} else {24.0};
            assert_eq!([caption[0]-x, caption[1]-y, y+h-meta[1]-meta[3], close[1]-y, x+w-close[0]-close[2]], [inset;5]);
          }
        }
    }

    #[test]
    fn switch_review_distinguishes_the_old_and_new_folders() {
        let mut rt = runtime(fixtures::scene_switch);
        let game = rt.state.selected_game().unwrap();
        let before = game.exe_path.clone();
        let target = rt.state.plan.target.clone().unwrap();
        let elements = rt.elements();
        for expected in ["Switch executable?", "Switch and reinstall", "winmm.dll", "version.dll", "RTXMFG-Streamline", &target, &game.work_dir] {
            assert!(elements.iter().any(|e|e.text.as_deref()==Some(expected)),"missing {expected}");
        }
        assert!(elements.iter().any(|e|e.text.as_deref().is_some_and(|t|t.contains("Nothing is copied"))));
        rt.click("install-dialog-confirm");
        rt.frame(0.0);
        assert!(rt.state.install_busy.is_none());
        rt.click("install-dialog-cancel");
        rt.frame(0.0);
        assert_eq!(rt.state.panel,Some(state::Panel::Executable));
        assert_eq!(rt.state.plan.target.as_ref(),Some(&target));
        assert_eq!(rt.state.selected_game().unwrap().exe_path,before);
    }

    #[test]
    fn managed_runtime_can_be_removed_but_a_game_runtime_cannot() {
        let mut rt = runtime(fixtures::scene_manage);
        assert!(!rt.elements().iter().any(|e|e.key.as_deref()==Some("install-streamline-toggle")));
        let game = &mut rt.state.games[0];
        game.install.as_mut().unwrap().streamline = true;
        game.compat.has_streamline = false;
        game.compat.has_streamline_folder = true;
        rt.state.default_scene_runtime();
        rt.frame(0.0);
        assert!(rt.state.install_streamline);
        rt.click("install-streamline-toggle");
        rt.frame(0.0);
        rt.click("install-card-install");
        rt.frame(0.0);
        assert_eq!(rt.state.install_dialog,state::InstallDialogMode::Replace);
        assert!(rt.elements().iter().any(|e|e.text.as_deref()==Some("Remove")));
        rt.click("install-dialog-cancel");
        rt.frame(0.0);
        rt.click("discard-install");
        rt.frame(0.0);
        assert!(rt.state.install_streamline);
    }

    #[test]
    fn manual_program_entry_rejects_escape_and_discard_restores_saved_choices() {
        let mut rt = runtime(fixtures::scene_programs);
        rt.click("enter-path");
        rt.frame(0.0);
        edit_value(&mut rt,"manual-exe","..\\Outside.exe");
        rt.click("manual-select");
        rt.frame(0.0);
        assert!(rt.state.plan.error.is_some());
        assert!(rt.state.plan.target.is_none());
        edit_value(&mut rt,"manual-exe","Binaries/Game_dx12.exe");
        rt.click("manual-select");
        rt.frame(0.0);
        assert!(rt.state.plan.target.as_ref().is_some_and(|p|p.ends_with("Binaries\\Game_dx12.exe")));
        rt.click("discard-install");
        rt.frame(0.0);
        assert!(rt.state.plan.target.is_none());
        assert_eq!(rt.state.selected_game().unwrap().exe_candidates.len(),3);
    }

    #[test]
    fn staged_program_is_not_applied_when_changing_tabs_or_cancelling() {
        let mut rt = runtime(fixtures::scene_filtered);
        assert!(rt.state.selected_game().unwrap().install.is_some());
        let before = rt.state.selected_exe.clone();
        rt.state.tab = state::WorkspaceTab::Overview;
        rt.frame(0.0);
        rt.click("executable");
        rt.frame(0.0);
        let launcher = format!("exe-{}", rt.state.selected_game().unwrap().exe_candidates[1].path);
        reveal(&mut rt, &launcher);
        rt.click(&launcher);
        rt.frame(0.0);
        assert_eq!(rt.state.selected_exe, before);
        assert!(rt.state.plan.target.is_some());
        rt.click("desk-Files");
        rt.frame(0.0);
        assert!(rt.elements().iter().any(|e|e.key.as_deref()==Some("files-copy")));
        rt.click("desk-Install");
        rt.frame(0.0);
        assert!(rt.state.plan.target.is_some());
        rt.click("panel-close");
        rt.frame(0.0);
        assert!(rt.state.plan.target.is_none());
        assert_eq!(rt.state.selected_exe,before);
    }

    #[test]
    fn toggle_marks_settings_dirty_and_revert_restores_them() {
        let mut rt = runtime(fixtures::scene_filtered);
        let before = rt.state.settings.form.clone().unwrap();
        rt.click("section-Menu");
        rt.frame(0.0);
        reveal(&mut rt, "settings-pinned-fps-switch");
        rt.click("settings-pinned-fps-switch");
        rt.frame(0.0);
        assert!(rt.state.settings.dirty());
        assert_ne!(
            rt.state.settings.form.as_ref().unwrap().pinned_fps,
            before.pinned_fps
        );
        rt.click("settings-revert");
        rt.frame(0.0);
        assert!(!rt.state.settings.dirty());
        assert_eq!(rt.state.settings.form.as_ref().unwrap(), &before);
    }

    #[test]
    fn menu_hotkey_capture_uses_physical_key_and_escape_cancels() {
        let mut rt = runtime(fixtures::scene_filtered);
        rt.click("section-Menu");
        rt.frame(0.0);
        reveal(&mut rt, "settings-toggle-key");
        rt.click("settings-toggle-key");
        rt.frame(0.0);
        assert_eq!(rt.state.settings.capture, Some(settings_state::CaptureTarget::ToggleKey));
        let mods = Mods { ctrl: true, cmd: true, ..Mods::default() };
        rt.physical_key_input(
            PhysicalInput::Key {
                key: PhysicalKeyCode::KeyK,
                mods,
                pressed: true,
                repeat: false,
                text: Some("K".into()),
                consumed_mods: Mods::default(),
            },
            KeyEvent { key: Key::Text("K".into()), mods },
            Some('k'),
        );
        rt.frame(0.0);
        assert!(rt.state.settings.capture.is_none());
        assert_eq!(rt.state.settings.form.as_ref().unwrap().toggle_key, "75");

        rt.click("settings-toggle-key");
        rt.frame(0.0);
        rt.key(KeyEvent { key: Key::Escape, mods: Mods::default() });
        rt.frame(0.0);
        assert!(rt.state.settings.capture.is_none());
        assert_eq!(rt.state.settings.form.as_ref().unwrap().toggle_key, "75");
    }

    #[test]
    fn shortcut_conflicts_preserve_both_bindings_and_return_focus() {
        let mut rt = runtime(fixtures::scene_filtered);
        rt.click("section-Keys");
        rt.frame(0.0);
        let form = rt.state.settings.form.as_mut().unwrap();
        form.toggle_key.clear();
        form.keybinds.insert("LowerMultiplier".into(), "Shift+Control+75".into());
        let before = form.clone();
        for (key, mods, owner) in [
            (Key::Backspace, Mods::default(), "Menu hotkey"),
            (Key::Text("K".into()), Mods {ctrl:true, shift:true, ..Mods::default()}, "Lower multiplier"),
        ] {
            rt.click("keybind-RaiseMultiplier");
            rt.frame(0.0);
            rt.key(KeyEvent {key,mods});
            rt.frame(0.0);
            assert_eq!(rt.state.panel,Some(state::Panel::ShortcutConflict("RaiseMultiplier")));
            assert!(rt.state.settings.capture_note.contains(owner));
            assert_eq!(rt.state.settings.form.as_ref(),Some(&before));
            rt.click("shortcut-done");
            rt.frame(0.0);
            assert_eq!(rt.presented_focus_key(),Some("keybind-RaiseMultiplier"));
        }
    }

    #[test]
    fn keybind_accepts_mouse_side_button() {
        let mut rt = runtime(fixtures::scene_filtered);
        rt.click("section-Keys");
        rt.frame(0.0);
        reveal(&mut rt, "keybind-RaiseMultiplier");
        rt.click("keybind-RaiseMultiplier");
        rt.frame(0.0);
        rt.button_down(500.0, 400.0, rune::PointerButton::Back);
        rt.button_up(500.0, 400.0, rune::PointerButton::Back);
        rt.frame(0.0);
        assert!(rt.state.settings.capture.is_none());
        assert_eq!(
            rt.state.settings.form.as_ref().unwrap().keybinds.get("RaiseMultiplier"),
            Some(&"0x05".to_string())
        );
    }

    #[test]
    fn batch_undo_includes_only_completed_changes_even_after_retry() {
        for retry in [false,true] {
            let mut rt=runtime(fixtures::scene_bulk_results);
            let first=rt.state.games[1].id.clone();
            if retry {
                rt.click("bulk-retry");rt.frame(0.0);
                rt.update(|s,_| {
                    let batch=s.bulk.as_mut().unwrap();
                    batch.rows[0].status=bulk_state::RowStatus::Ok;
                    batch.phase=bulk_state::BulkPhase::Done;
                });
                rt.frame(0.0);
            }
            rt.click("bulk-undo");rt.frame(0.0);
            let batch=rt.state.bulk.as_ref().unwrap();
            assert!(batch.reversing);
            assert_eq!(batch.rows.len(),if retry {2} else {1});
            assert_eq!(batch.rows[0].game.id,first);
            assert!(!batch.can_undo());
            assert!(rt.state.games[1].install.is_some());
        }
    }

    #[test]
    fn bulk_retry_only_rechecks_failed_games() {
        let mut rt=runtime(fixtures::scene_bulk_results);
        let failed=rt.state.games[2].id.clone();
        assert!(rt.elements().iter().any(|e|e.text.as_deref()==Some("1 completed / 1 failed / 1 skipped")));
        rt.click("bulk-retry");
        rt.frame(0.0);
        let batch=rt.state.bulk.as_ref().unwrap();
        assert_eq!(batch.rows.len(),1);
        assert_eq!(batch.rows[0].game.id,failed);
        assert_eq!(batch.ready(),1);
        rt.click("bulk-install-start");
        rt.frame(0.0);
        assert_eq!(rt.state.bulk.as_ref().unwrap().phase,bulk_state::BulkPhase::Names);
        rt.click("bulk-cancel");
        rt.frame(0.0);
        assert!(rt.state.bulk.is_none());
    }

    #[test]
    fn bulk_progress_blocks_escape_and_no_target_is_skipped() {
        let mut rt=runtime(fixtures::scene_bulk_progress);
        rt.key(KeyEvent{key:Key::Escape,mods:Mods::default()});
        rt.frame(0.0);
        assert_eq!(rt.state.bulk.as_ref().unwrap().phase,bulk_state::BulkPhase::Running);
        let mut rt=runtime(fixtures::scene_populated);
        rt.state.games[1].exe_path=None;
        let id=rt.state.games[1].id.clone();
        bulk_state::begin_install(&mut rt.state,vec![id]);
        rt.frame(0.0);
        assert_eq!(rt.state.bulk.as_ref().unwrap().ready(),0);
        assert!(rt.elements().iter().any(|e|e.key.as_deref()==Some("bulk-install-start") && e.disabled));
    }

    #[test]
    fn bulk_pickers_have_unique_keys_beyond_twenty_games() {
        let mut rt=runtime(fixtures::scene_populated);
        let mut ids=Vec::new();
        for n in 0..24 {
            let mut game=rt.state.games[2].clone();
            game.id=format!("test-{n}");
            game.name=format!("Game {n}");
            ids.push(game.id.clone());
            rt.state.games.push(game);
        }
        bulk_state::begin_install(&mut rt.state,ids);
        rt.frame(0.0);
        reveal(&mut rt,"bulk-proxy-23");
        rt.click("bulk-proxy-23");
        pick(&mut rt,"dinput8.dll");
        rt.frame(0.0);
        let batch=rt.state.bulk.as_ref().unwrap();
        assert_eq!(batch.rows[23].choice,"dinput8.dll");
        assert_ne!(batch.rows[22].choice,"dinput8.dll");
    }

    #[test]
    fn rounded_progress_card_is_inset_on_all_four_sides() {
        for size in [(960.0,620.0),(620.0,540.0),(1280.0,800.0)] {
            let mut s=UiState::new(None);
            fixtures::scene_install_progress(&mut s);
            let mut rt=Runtime::new(s,view::view,size,Env::new(true,1.0)).strict_keys(true);
            rt.frame(0.0);
            let elements=rt.elements();
            let bounds=|key| elements.iter().find(|e|e.key.as_deref()==Some(key)).unwrap().rect;
            let [x,y,w,h]=bounds("desk-content");
            let [left,top,width,height]=bounds("install-stages");
            let pad=if size.0<672.0 {20.0} else {24.0};
            assert_eq!([left-x,top-y,x+w-left-width,y+h-top-height],[pad;4]);
        }
    }

    #[test]
    fn installation_progress_cannot_be_dismissed_or_started_twice() {
        let mut rt = runtime(fixtures::scene_install_progress);
        rt.key(KeyEvent {key:Key::Escape,mods:Mods::default()});
        rt.frame(0.0);
        assert_eq!(rt.state.install_busy,Some(2));
        assert_eq!(rt.state.install_dialog,state::InstallDialogMode::Replace);
        let elements = rt.elements();
        assert!(elements.iter().any(|e|e.text.as_deref()==Some("3 of 5")));
        assert!(!elements.iter().any(|e|matches!(e.key.as_deref(),Some("install-dialog-confirm"|"panel-close"))));
    }

    #[test]
    fn failed_install_keeps_the_plan_and_routes_package_errors_to_updates() {
        let mut rt = runtime(fixtures::scene_install_failure);
        let staged = rt.state.plan.target.clone();
        rt.click("install-retry");
        rt.frame(0.0);
        assert!(rt.state.install_busy.is_none());
        rt.click("install-recovery-back");
        rt.frame(0.0);
        assert_eq!(rt.state.panel,Some(state::Panel::Executable));
        assert_eq!(rt.state.plan.target,staged);
        assert!(rt.state.install_error.is_none());
        let mut rt = runtime(fixtures::scene_install_failure);
        rt.update(|s,_| s.updates.package_error=Some("Download failed".into()));
        rt.frame(0.0);
        rt.click("install-updates");
        rt.frame(0.0);
        assert_eq!(rt.state.panel,Some(state::Panel::Updates));
        assert!(rt.state.plan.target.is_none());
    }

    #[test]
    fn fresh_install_offers_setup_undo_or_done() {
        for key in ["installed-guide","installed-undo","installed-done"] {
            let mut rt = runtime(fixtures::scene_installed);
            let before = rt.state.settings.form.clone();
            rt.click(key);
            rt.frame(0.0);
            assert_eq!(rt.state.settings.form,before);
            assert_eq!(rt.state.settings.editor.guide.is_some(),key=="installed-guide");
            assert_eq!(rt.state.install_dialog,if key=="installed-undo" {state::InstallDialogMode::Undo} else {state::InstallDialogMode::None});
            assert!(rt.state.install_busy.is_none());
        }
    }

    #[test]
    fn restore_review_returns_to_manage_and_uninstall_does_not_restore() {
        let mut rt = runtime(fixtures::scene_restore);
        assert!(rt.elements().iter().any(|e| e.text.as_deref() == Some("Restore v1.7.3?")));
        rt.click("install-dialog-confirm");
        rt.frame(0.0);
        assert!(rt.state.install_busy.is_none());
        rt.click("install-dialog-cancel");
        rt.frame(0.0);
        assert_eq!(rt.state.panel, Some(state::Panel::Install));
        assert_eq!(rt.state.install_dialog, state::InstallDialogMode::None);
        let rt = runtime(fixtures::scene_install_undo);
        assert!(rt.elements().iter().any(|e| e.text.as_deref() == Some("Uninstall mod?")));
        assert!(!rt.elements().iter().any(|e| e.text.as_deref() == Some("Restore v1.7.3?")));
    }

    #[test]
    fn install_dialog_closes_on_cancel_and_returns_focus() {
        let mut rt = runtime(fixtures::scene_install_undo);
        assert_eq!(rt.state.install_dialog, state::InstallDialogMode::Undo);
        rt.click("install-dialog-cancel");
        rt.frame(0.0);
        assert_eq!(rt.state.install_dialog, state::InstallDialogMode::None);
        assert_eq!(rt.presented_focus_key(), Some("game-undo"));
    }

    #[test]
    fn picker_is_in_window_and_escape_only_dismisses_the_list() {
        let mut rt=runtime(fixtures::scene_manage);
        let key=|rt:&mut Runtime<UiState>,key|{rt.key(KeyEvent{key,mods:Mods::default()});rt.frame(0.0);};
        rt.click("proxy-trigger");rt.frame(0.0);
        assert!(rt.popup_menu().is_none());
        key(&mut rt,Key::Escape);
        assert!(rt.state.picker.is_none());
        assert_eq!(rt.state.panel,Some(state::Panel::Install));
        assert_eq!(rt.presented_focus_key(),Some("proxy-trigger"));
        key(&mut rt,Key::Down);
        assert!(rt.state.picker.is_some());
        key(&mut rt,Key::Text("v".into()));
        key(&mut rt,Key::Enter);
        assert_eq!(rt.state.dll_name,"version.dll");
        rt.click("proxy-trigger");rt.frame(0.0);
        let (x,y)=rt.find("desk-Files").unwrap();
        rt.pointer_down(x,y);rt.pointer_up(x,y);rt.frame(0.0);
        assert!(rt.state.picker.is_none());
        assert_eq!(rt.state.panel,Some(state::Panel::Install));
    }

    #[test]
    fn long_picker_flips_above_and_scrolls_to_the_last_option() {
        let mut rt=runtime(fixtures::scene_populated);
        rt.set_viewport((960.0,620.0),1.0);rt.frame(0.0);
        rt.update(|s,tx| {
            let menu=rune::PopupMenu::picker((0..40).map(|i|(i.to_string(),format!("{i} FPS"))),"0");
            picker::Picker::new(menu,"limit",|s,id,_|s.quick_fps.replace_text(id.unwrap().to_owned())).show(s,tx);
        });
        rt.frame(0.0);
        let rect=|rt:&Runtime<UiState>,key:&str|rt.elements().iter().find(|e|!e.exiting && e.key.as_deref()==Some(key)).unwrap().rect;
        let menu=rect(&rt,"picker-menu");
        let trigger=rect(&rt,"limit");
        assert!(menu[1]>=7.0 && menu[1]+menu[3]<=trigger[1] && menu[3]<=380.0,"{menu:?} {trigger:?}");
        rt.key(KeyEvent{key:Key::End,mods:Mods::default()});
        for _ in 0..40 {rt.frame(1.0/60.0);}
        let last=rect(&rt,"pick-limit-39");
        assert!(last[1]+last[3]<=menu[1]+menu[3] && last[1]>=menu[1],"{last:?} {menu:?}");
        let (x,y)=rt.find("pick-limit-39").unwrap();
        rt.pointer_down(x,y);rt.pointer_up(x,y);rt.frame(0.0);
        assert_eq!(rt.state.quick_fps.text,"39");
        rt.click("limit");rt.frame(0.0);
        assert!(rt.state.picker.is_some());
        rt.set_viewport((1100.0,720.0),1.0);rt.frame(0.0);rt.frame(0.0);
        assert!(rt.state.picker.is_none());
    }

    #[test]
    fn notices_anchor_to_the_right_and_leave_the_caption_controls_clear() {
        for (width,height) in [(1280.0,800.0),(960.0,620.0),(620.0,510.0)] {
            let mut initial=UiState::new(None);
            fixtures::scene_notices(&mut initial);
            let mut rt=Runtime::new(initial,view::view,(width,height),Env::new(true,1.0)).strict_keys(true);
            rt.frame(0.0);
            let elements=rt.elements();
            let rect=|key|elements.iter().find(|e|e.key.as_deref()==Some(key)).unwrap().rect;
            let [x,y,w,h]=rect("toast-3");
            assert!((x+w-width+14.0).abs()<0.1,"{x} {w} {width}");
            assert!(w<=445.0 && h>=45.0);
            if width>660.0 {assert_eq!(y,rect("topbar")[3]+13.0);} else {assert_eq!(y+h,height-8.0);}
            let prior=rect("prior-notices");
            assert_eq!(prior[1]+prior[3],height-100.0);
            rt.click("toast-dismiss-3");rt.frame(0.0);
            assert!(!rt.elements().iter().any(|e|!e.exiting && e.key.as_deref().is_some_and(|k|k.starts_with("toast-dismiss-"))));
        }
    }

    #[test]
    fn file_tab_hover_changes_ink_not_background() {
        let mut rt=runtime(fixtures::scene_manage);
        let tab=|rt:&Runtime<UiState>|rt.elements().into_iter().find(|e|e.key.as_deref()==Some("desk-Files")).unwrap();
        let before=tab(&rt);
        let (x,y)=rt.find("desk-Files").unwrap();
        rt.pointer_move(x,y);
        for _ in 0..36 {rt.frame(1.0/60.0);}
        let hovered=tab(&rt);
        assert_eq!(hovered.rect,before.rect);
        assert_eq!(hovered.fill,rune::Color::TRANSPARENT);
        assert_eq!(hovered.effective_fill,before.effective_fill);
        rt.pointer_down(x,y);rt.frame(0.0);
        let light=rt.elements().into_iter().find(|e|e.key.as_deref()==Some("button-light-0")).unwrap();
        assert!(light.rect[0]<before.rect[0] && light.rect[2]>before.rect[2]);
        rt.pointer_up(x,y);rt.frame(0.0);
        assert_eq!(rt.state.panel,Some(state::Panel::Files));
    }

    #[test]
    fn proxy_dropdown_opens_and_selects_a_proxy() {
        let mut rt = runtime(fixtures::scene_populated);
        rt.click("game-install");
        rt.frame(0.0);
        rt.click("proxy-trigger");
        rt.frame(0.0);
        assert!(rt.state.picker.is_some());
        let elements = rt.elements();
        let trigger = elements
            .iter()
            .find(|element| element.key.as_deref() == Some("proxy-trigger"))
            .expect("proxy trigger");
        let menu = elements
            .iter()
            .find(|element| element.key.as_deref() == Some("picker-menu"))
            .expect("proxy menu");
        assert!(menu.rect[1] >= trigger.rect[1] + trigger.rect[3], "proxy menu must sit below its trigger, not at the window origin: {:?} vs {:?}", menu.rect, trigger.rect);
        assert!((menu.rect[0]+menu.rect[2]-trigger.rect[0]-trigger.rect[2]).abs() <= 1.0, "proxy menu must align with its trigger");
        let tree = rt.accessibility_tree();
        assert!(tree.nodes.iter().any(|(_, node)| node.label() == Some("version.dll")));
        pick(&mut rt,"version.dll");
        rt.frame(0.0);
        assert_eq!(rt.state.dll_name, "version.dll");
        assert!(rt.state.picker.is_none());
    }

    #[test]
    fn wizard_changes_visible_steps_with_mode_and_resets_to_recommended() {
        let mut rt = runtime(fixtures::scene_wizard);
        assert!(rt.state.settings.editor.guide.is_some());
        assert_eq!(rt.state.settings.editor.guide.as_ref().unwrap().step, wizard_state::WizardStep::Mode);
        rt.click("settings-mode-dynamic");
        rt.frame(0.0);
        assert_eq!(rt.state.settings.form.as_ref().unwrap().mode, "dynamic");
        rt.click("wizard-next");
        rt.frame(0.0);
        assert_eq!(rt.state.settings.editor.guide.as_ref().unwrap().step, wizard_state::WizardStep::Target);
        rt.click("wizard-reset");
        rt.frame(0.0);
        let wizard = rt.state.settings.editor.guide.as_ref().unwrap();
        assert_eq!(wizard.step, wizard_state::WizardStep::Mode);
        assert_eq!(rt.state.settings.form.as_ref().unwrap().mode, "follow");
        assert_eq!(rt.state.settings.form.as_ref().unwrap().multiplier, 2);
    }

    #[test]
    fn draft_keeps_invalid_text_across_games_without_applying() {
        let mut rt=runtime(fixtures::scene_quality);
        let game=rt.state.selected_id.clone().unwrap();
        let other=rt.state.games[1].id.clone();
        let saved=rt.state.settings.saved.clone();
        edit_value(&mut rt,"input-dlss-high","48");
        rt.click(&format!("game-row-{other}"));
        rt.frame(0.0);
        rt.click("pending-keep");
        rt.frame(0.0);
        assert_eq!(rt.state.selected_id.as_ref(),Some(&other));
        assert!(!rt.state.settings.dirty());
        assert!(rt.elements().iter().any(|e|e.key.as_ref()==Some(&format!("draft-{game}"))));
        rt.click(&format!("game-row-{game}"));
        rt.frame(0.0);
        assert_eq!(rt.state.tab,state::WorkspaceTab::Settings);
        assert_eq!(rt.state.settings.saved,saved);
        assert_eq!(rt.state.settings.editor.inputs["dlss-high"].text,"48");
        assert!(rt.state.settings.editor.invalid.contains("dlss-high"));
        rt.key(KeyEvent{key:Key::Escape,mods:Mods::default()});
        rt.frame(0.0);
        rt.click("pending-discard");
        rt.frame(0.0);
        assert_eq!(rt.state.settings.form,saved);
        assert!(!rt.state.settings.dirty());
    }

    #[test]
    fn draft_does_not_follow_the_same_game_to_another_work_folder() {
        let mut s=UiState::new(None);
        fixtures::scene_quality(&mut s);
        let before=s.selected_game().unwrap().clone();
        let draft=s.settings.form.clone();
        let mut moved=before.clone();
        moved.work_dir.push_str("\\bin");
        s.replace_game(moved);
        assert!(!s.settings.dirty());
        assert_ne!(s.settings.form,draft);
        s.replace_game(before);
        assert_eq!(s.settings.form,draft);
        assert!(s.settings.dirty());
    }

    #[test]
    fn draft_quick_save_and_undo_preserve_unrelated_changes() {
        let mut rt=runtime(fixtures::scene_quality);
        let saved=rt.state.settings.saved.clone();
        let form=rt.state.settings.form.clone();
        for key in ["return","pending-stay","return","pending-keep","rate-5"] {
            rt.click(key);
            rt.frame(0.0);
        }
        let profile=rt.state.settings.saved.as_ref().unwrap();
        assert_eq!(profile.multiplier,5);
        assert_eq!(profile.dlss_quality,0);
        let draft=rt.state.settings.form.as_ref().unwrap();
        assert_eq!((draft.multiplier,draft.dlss_quality),(5,7));
        rt.click("undo-settings");
        rt.frame(0.0);
        assert_eq!(rt.state.settings.saved,saved);
        assert_eq!(rt.state.settings.form,form);
        for key in ["tab-Settings","settings-save"] {
            rt.click(key);
            rt.frame(0.0);
        }
        assert_eq!(rt.state.settings.saved,form);
        assert!(!rt.state.settings.dirty());
        rt.click("undo-settings");
        rt.frame(0.0);
        assert_eq!(rt.state.settings.saved,saved);
        assert_eq!(rt.state.settings.form,saved);
    }

    #[test]
    fn draft_conflicting_quick_change_needs_confirmation() {
        let mut rt=runtime(fixtures::scene_populated);
        rt.state.settings.form.as_mut().unwrap().multiplier=6;
        rt.frame(0.0);
        rt.click("rate-5");
        rt.frame(0.0);
        assert_eq!(rt.state.pending_intent,Some(state::PendingIntent::Quick));
        rt.click("pending-stay");
        rt.frame(0.0);
        assert_eq!(rt.state.settings.form.as_ref().unwrap().multiplier,6);
        assert_eq!(rt.state.settings.saved.as_ref().unwrap().multiplier,3);
        rt.click("rate-5");
        rt.frame(0.0);
        rt.click("pending-discard");
        rt.frame(0.0);
        assert_eq!(rt.state.settings.saved.as_ref().unwrap().multiplier,5);
        assert!(!rt.state.settings.dirty());
    }

    #[test]
    fn selecting_another_game_with_dirty_settings_asks_first() {
        let mut rt = runtime(fixtures::scene_filtered);
        rt.update(|s, _| {
            if let Some(form) = &mut s.settings.form {
                form.pinned_fps = !form.pinned_fps;
            }
            s.filter = state::RailFilter::All;
        });
        rt.frame(0.0);
        let selected_before = rt.state.selected_id.clone().unwrap();
        let target = rt.state.games[1].id.clone();
        let target_key = format!("game-row-{target}");
        rt.click(&target_key);
        rt.frame(0.0);
        assert_eq!(rt.state.selected_id.as_deref(), Some(selected_before.as_str()));
        assert!(matches!(rt.state.pending_intent, Some(state::PendingIntent::Select(_))));
        rt.click("pending-stay");
        rt.frame(0.0);
        assert!(rt.state.pending_intent.is_none());
        assert_eq!(rt.state.selected_id.as_deref(), Some(selected_before.as_str()));
    }

    #[test]
    fn wizard_exit_restores_the_prior_draft_and_section() {
        let mut rt=runtime(fixtures::scene_quality);
        let original=rt.state.settings.form.clone();
        let saved=rt.state.settings.saved.clone();
        for key in ["guide","settings-mode-dynamic","wizard-next","wizard-reset","guide"] {
            rt.click(key);
            rt.frame(0.0);
        }
        assert!(rt.state.settings.editor.guide.is_none());
        assert_eq!(rt.state.settings.editor.section,fields::Section::Quality);
        assert_eq!(rt.state.settings.form,original);
        assert_eq!(rt.state.settings.saved,saved);
        assert!(rt.state.settings.dirty());
    }

    #[test]
    fn wizard_quality_review_apply_and_undo_use_one_profile() {
        let mut rt=runtime(fixtures::scene_wizard);
        let saved=rt.state.settings.saved.clone();
        rt.click("step-Quality");
        rt.frame(0.0);
        rt.click("settings-dlss-quality");
        pick(&mut rt,"6");
        rt.frame(0.0);
        edit_value(&mut rt,"input-dlss-percent","102");
        rt.click("wizard-next");
        rt.frame(0.0);
        assert_eq!(rt.state.settings.editor.guide.as_ref().unwrap().step,wizard_state::WizardStep::Quality);
        edit_value(&mut rt,"input-dlss-percent","73");
        rt.click("step-Summary");
        rt.frame(0.0);
        reveal(&mut rt,"review-dlss-percent");
        rt.click("review-dlss-percent");
        rt.frame(0.0);
        assert_eq!(rt.state.settings.editor.guide.as_ref().unwrap().step,wizard_state::WizardStep::Quality);
        assert_eq!(rt.state.settings.saved,saved);
        rt.click("step-Summary");
        rt.frame(0.0);
        rt.click("wizard-save");
        rt.frame(0.0);
        assert_eq!(rt.state.settings.saved.as_ref().unwrap().dlss_quality_percent,73);
        assert_eq!(rt.state.tab,state::WorkspaceTab::Overview);
        assert!(rt.state.settings.editor.guide.is_none());
        rt.click("undo-settings");
        rt.frame(0.0);
        assert_eq!(rt.state.settings.saved,saved);
    }

    #[test]
    fn wizard_summary_is_rendered_and_close_returns_to_settings() {
        let mut rt = runtime(fixtures::scene_wizard_summary);
        assert_eq!(rt.state.settings.editor.guide.as_ref().unwrap().step, wizard_state::WizardStep::Summary);
        let tree = rt.accessibility_tree();
        assert!(tree.nodes.iter().any(|(_, node)| node.label() == Some("Apply settings")));
        let save = rt
            .elements()
            .into_iter()
            .find(|element| element.key.as_deref() == Some("wizard-save"))
            .expect("Save settings button");
        assert!(save.rect[1] + save.rect[3] <= 780.0, "summary footer must stay on screen: {:?}", save.rect);
        rt.click("guide");
        rt.frame(0.0);
        assert!(rt.state.settings.editor.guide.is_none());
        assert_eq!(rt.state.tab,state::WorkspaceTab::Settings);
    }

    #[test]
    fn modal_fades_in_place_and_releases_hit_testing_on_close() {
        let mut rt=runtime(fixtures::scene_populated);
        let face=|rt:&Runtime<UiState>, key:&str|rt.elements().iter().find(|e|e.key.as_deref()==Some(key))
            .map(|e|(e.rect,e.opacity*e.layer_opacity,e.exiting,e.scale));
        let (x,y)=rt.find("preferences").unwrap();
        rt.pointer_down(x,y);rt.pointer_up(x,y);rt.frame(0.0);
        let start=face(&rt,"preferences-dialog").unwrap();
        for i in 1..=40 {
            rt.frame(1.0/60.0);
            let (rect,alpha,exiting,scale)=face(&rt,"preferences-dialog").unwrap();
            assert_eq!(rect,start.0);
            assert!(!exiting);
            assert_eq!(scale,1.0);
            if i==6 {
                let shade=face(&rt,"scrim").unwrap().1;
                assert!(alpha>0.0 && alpha<shade && shade<1.0,"{start:?} {alpha} {shade}");
            }
        }
        assert_eq!(face(&rt,"preferences-dialog").unwrap().1,1.0);
        let (x,y)=rt.find("prefs-Controls").unwrap();
        rt.pointer_down(x,y);rt.pointer_up(x,y);rt.frame(0.0);
        let tab=face(&rt,"prefs-controls").unwrap();
        assert!((tab.1-0.3).abs()<0.01,"{tab:?}");
        for _ in 0..36 {rt.frame(1.0/60.0);}
        assert_eq!(face(&rt,"prefs-controls").unwrap().0,tab.0);
        let (x,y)=rt.find("pref-cancel").unwrap();
        rt.pointer_down(x,y);rt.pointer_up(x,y);rt.frame(0.0);
        assert!(rt.state.panel.is_none());
        assert_ne!(rt.element_at_with(x,y,rune::Pick::new().interactive(true)).as_ref().and_then(|hit|hit.key()),Some("pref-cancel"));
        for _ in 0..10 {rt.frame(1.0/60.0);}
        let (_,alpha,exiting,_)=face(&rt,"preferences-shade").unwrap();
        assert!(exiting && alpha>0.0 && alpha<1.0,"{exiting} {alpha}");
        for key in ["scrim","preferences-dialog"] {
            let (_,opacity,_,_)=face(&rt,key).unwrap();
            assert!(opacity>0.0 && opacity<1.0,"{key}: {opacity}");
        }
        for _ in 0..26 {rt.frame(1.0/60.0);}
        assert!(face(&rt,"preferences-shade").is_none());
        rt.update(|s,_|s.prefs.still=true);rt.frame(0.0);
        rt.click("preferences");rt.frame(0.0);
        assert_eq!(face(&rt,"preferences-dialog").unwrap().1,1.0);
    }

    #[test]
    fn preference_cancel_reverts_live_preview_without_touching_a_game() {
        let mut rt=runtime(fixtures::scene_preferences);
        let saved=rt.state.settings.saved.clone();
        let before=rt.state.prefs.clone();
        for key in ["grain-Strong","pref-still","zoom-125","prefs-Controls","pref-hints","practice-up"] {
            rt.click(key);
            rt.frame(0.0);
        }
        assert_eq!(rt.state.prefs.grain,prefs::Grain::Strong);
        assert_eq!(rt.state.zoom,1.25);
        assert!(!rt.state.prefs.hints);
        assert_eq!(rt.state.preview.practice.text,"121");
        rt.click("pref-drag");
        pick(&mut rt,"Fast");
        rt.frame(0.0);
        assert_eq!(rt.state.prefs.drag,prefs::DragSpeed::Fast);
        rt.key(KeyEvent{key:Key::Escape,mods:Mods::default()});
        rt.frame(0.0);
        assert!(rt.state.panel.is_none());
        assert_eq!(rt.state.prefs,before);
        assert_eq!(rt.state.zoom,before.zoom);
        assert_eq!(rt.state.settings.form,saved);
    }

    #[test]
    fn preference_validation_tab_change_apply_and_reset() {
        let mut rt=runtime(fixtures::scene_preferences);
        edit_value(&mut rt,"workspace-zoom","176");
        rt.click("pref-apply");
        rt.frame(0.0);
        assert_eq!(rt.state.panel,Some(state::Panel::Preferences));
        for key in ["prefs-Controls","prefs-Appearance","grain-Off","pref-sort"] {rt.click(key);rt.frame(0.0);}
        pick(&mut rt,"Z-A");
        rt.frame(0.0);
        assert_eq!(rt.state.preview.zoom.text,"100");
        assert_eq!(rt.state.order,state::Sort::Ascending);
        edit_value(&mut rt,"workspace-zoom","115");
        rt.click("pref-apply");
        rt.frame(0.0);
        assert_eq!(rt.state.order,state::Sort::Descending);
        assert_eq!(rt.state.prefs.grain,prefs::Grain::Off);
        assert_eq!(rt.state.zoom,1.15);
        for key in ["preferences","pref-reset","pref-apply"] {rt.click(key);rt.frame(0.0);}
        assert_eq!(rt.state.prefs,prefs::UiPrefs::default());
    }

    #[test]
    fn preference_hold_repeats_until_release() {
        let mut rt=runtime(fixtures::scene_controls);
        let (x,y)=rt.find("practice-up").unwrap();
        rt.pointer_down(x,y);
        rt.frame(0.0);
        assert_eq!(rt.state.preview.practice.text,"121");
        for _ in 0..60 {rt.frame(1.0/60.0);}
        rt.pointer_up(x,y);
        rt.frame(0.0);
        let stopped=rt.state.preview.practice.text.clone();
        assert!(stopped.parse::<i32>().unwrap()>122);
        for _ in 0..60 {rt.frame(1.0/60.0);}
        assert_eq!(rt.state.preview.practice.text,stopped);
    }

    #[test]
    fn preferences_zoom_label_is_centered_and_opens_the_preset_menu() {
        let mut rt = runtime(fixtures::scene_populated);
        rt.click("preferences");
        rt.update(|s, _| s.zoom = 1.0);
        rt.frame(0.0);
        rt.frame(0.0);
        let elements = rt.elements();
        let percent = elements
            .iter()
            .find(|element| element.key.as_deref() == Some("zoom-percent"))
            .expect("zoom percent button");
        let label = elements
            .iter()
            .find(|element| element.key.as_deref() == Some("zoom-percent-label"))
            .expect("zoom percent label");
        let dx = (label.rect[0] + label.rect[2] / 2.0)
            - (percent.rect[0] + percent.rect[2] / 2.0);
        let dy = (label.rect[1] + label.rect[3] / 2.0)
            - (percent.rect[1] + percent.rect[3] / 2.0);
        assert!(dx.abs() <= 1.0, "zoom label should be horizontally centered: dx={dx}");
        assert!(dy.abs() <= 1.0, "zoom label should be vertically centered: dy={dy}");
        assert_eq!(percent.help.as_deref(), Some("UI zoom 100%"));

        rt.click("zoom-percent");
        rt.frame(0.0);
        let menu = &rt.state.picker.as_ref().expect("zoom preset menu").menu;
        let items: Vec<(String, bool)> = menu
            .entries()
            .iter()
            .filter_map(|entry| match entry {
                rune::PopupEntry::Item(item) => Some((item.id().to_string(), item.is_checked())),
                _ => None,
            })
            .collect();
        assert_eq!(
            items,
            vec![
                ("80".to_string(), false),
                ("90".to_string(), false),
                ("100".to_string(), true),
                ("110".to_string(), false),
                ("125".to_string(), false),
                ("150".to_string(), false),
                ("reset".to_string(), false),
            ]
        );
        pick(&mut rt,"125");
        rt.frame(0.0);
        assert!((rt.state.zoom - 1.25).abs() < 0.001);

        rt.click("zoom-percent");
        rt.frame(0.0);
        assert!((rt.state.zoom - 1.25).abs() < 0.001, "clicking the percentage must open the menu, not reset it");
        pick(&mut rt,"reset");
        rt.frame(0.0);
        assert!((rt.state.zoom - 1.0).abs() < 0.001);
    }

    #[test]
    fn library_context_actions_follow_the_focused_game() {
        let mut rt=runtime(fixtures::scene_populated);
        let id=rt.state.games[1].id.clone();
        rt.update(|_,tx|tx.focus(format!("game-row-{id}"),true));
        rt.frame(0.0);
        rt.key(KeyEvent{key:Key::ContextMenu,mods:Mods::default()});
        rt.frame(0.0);
        pick(&mut rt,"settings");
        rt.frame(0.0);
        assert_eq!(rt.state.selected_id.as_ref(),Some(&id));
        assert_eq!(rt.state.settings.game_id.as_ref(),Some(&id));
        assert_eq!(rt.state.tab,state::WorkspaceTab::Settings);
    }

    #[test]
    fn background_updates_show_progress_without_blocking_navigation() {
        let mut rt=runtime(fixtures::scene_updating);
        for width in [960.0,670.0] {
            rt.set_viewport((width,620.0),1.0);rt.frame(0.0);
            assert!(rt.elements().iter().any(|e|e.text.as_deref()==Some("3 / 12  -  Updating Cyberpunk 2077")));
            rt.click("background-activity");rt.frame(0.0);
            assert_eq!(rt.state.panel,Some(state::Panel::Updates));
            rt.key(KeyEvent{key:Key::Escape,mods:Mods::default()});rt.frame(0.0);
            assert!(rt.state.panel.is_none());
        }
        rt.click("game-row-sample-2");rt.frame(0.0);
        assert_eq!(rt.state.selected_id.as_deref(),Some("sample-2"));
        rt.click("game-install");rt.frame(0.0);
        assert!(rt.elements().iter().any(|e|e.path.contains("mod-dialog") && e.text.as_deref()==Some("3 / 12  -  Updating Cyberpunk 2077")));
        rt.update(|s,_|{s.auto_update_busy=false;s.updating_all=false;s.update_progress=None;});rt.frame(0.0);
        assert!(!rt.elements().iter().any(|e|!e.exiting && e.key.as_deref()==Some("background-activity")));
    }

    #[test]
    fn long_library_keeps_row_pitch_and_keyboard_focus_across_windows() {
        let mut rt=runtime(fixtures::scene_large_library);
        let first=rt.state.visible_games().first().unwrap().id.clone();
        let last=rt.state.visible_games().last().unwrap().id.clone();
        let key=format!("game-row-{first}");
        rt.update(move |_,tx|tx.focus(key,true));rt.frame(0.0);
        for (command,id) in [(Key::End,last),(Key::Home,first)] {
            rt.key(KeyEvent{key:command,mods:Mods::default()});
            for _ in 0..8 {rt.frame(1.0/60.0);}
            assert_eq!(rt.state.selected_id.as_ref(),Some(&id));
            let target=format!("game-row-{id}");
            assert_eq!(rt.presented_focus_key(),Some(target.as_str()));
            let elements=rt.elements();
            let viewport=elements.iter().find(|e|e.key.as_deref()==Some("rail-scroll")).unwrap().rect;
            let row=elements.iter().find(|e|e.key.as_deref()==Some(&target)).unwrap().rect;
            assert!(row[1]>=viewport[1]-1.0 && row[1]+row[3]<=viewport[1]+viewport[3]+1.0,"{row:?} {viewport:?}");
            let rows=elements.iter().filter(|e|e.key.as_deref()==Some("row-surface")).map(|e|e.rect).collect::<Vec<_>>();
            assert!((10..80).contains(&rows.len()));
            for pair in rows.windows(2) {assert_eq!(pair[1][1]-pair[0][1]-pair[0][3],4.0);}
        }
    }

    #[test]
    fn hovering_game_reveals_working_actions_without_moving_the_row() {
        let mut rt=runtime(fixtures::scene_large_library);
        let key="game-row-sample-2";
        let pos=rt.find(key).unwrap();
        rt.pointer_move(pos.0,pos.1);
        for _ in 0..36 {rt.frame(1.0/60.0);}
        assert_eq!(rt.find(key),Some(pos));
        let (x,y)=rt.find("more-sample-2").unwrap();
        rt.pointer_move(x,y);rt.frame(0.0);
        rt.pointer_down(x,y);rt.pointer_up(x,y);rt.frame(0.0);
        pick(&mut rt,"files");
        assert_eq!(rt.state.selected_id.as_deref(),Some("sample-2"));
        assert_eq!(rt.state.panel,Some(state::Panel::Files));
    }

    #[test]
    fn filtering_staggers_rows_without_moving_them() {
        let mut rt=runtime(fixtures::scene_populated);
        let rows=|rt:&Runtime<UiState>|rt.elements().iter().filter(|e|!e.exiting && e.key.as_deref().is_some_and(|k|k.starts_with("game-row-")))
            .map(|e|(e.rect,e.opacity*e.layer_opacity)).collect::<Vec<_>>();
        let (x,y)=rt.find("filter-clean").unwrap();
        rt.pointer_down(x,y);rt.pointer_up(x,y);rt.frame(0.0);
        let start=rows(&rt);
        assert!(start.len()>=2);
        assert!((start[0].1-0.3).abs()<0.01,"{start:?}");
        rt.frame(0.01);
        let next=rows(&rt);
        assert!(next[0].1>next[1].1,"{next:?}");
        for _ in 0..42 {rt.frame(1.0/60.0);}
        for (i,(rect,alpha)) in rows(&rt).iter().enumerate() {
            assert_eq!(rect,&start[i].0);
            assert_eq!(*alpha,1.0);
        }
        rt.update(|s,tx|{s.search.replace_text("lies");library::refresh(s,tx);});rt.frame(0.0);
        assert!((rows(&rt)[0].1-0.72).abs()<0.01);
    }

    #[test]
    fn library_filters_reset_and_follow_visible_results() {
        let mut rt=runtime(fixtures::scene_workbench);
        let first=rt.state.selected_id.clone();
        rt.click("filter-clean");
        rt.frame(0.0);
        assert_ne!(rt.state.selected_id,first);
        assert_eq!(rt.state.selected_game().unwrap().name,"Lies of P");
        rt.click("compat-filter");
        rt.frame(0.0);
        rt.click("fit-Supported");
        rt.frame(0.0);
        assert_eq!(rt.state.filter,state::RailFilter::All);
        assert_eq!(rt.state.compatibility,state::RailFilter::Supported);
        rt.click("active-filter");
        rt.frame(0.0);
        assert_eq!(rt.state.visible_games().len(),4);
        rt.update(|s,tx|{s.search.replace_text("godofwar-ragnarok");state::poll(s,0.0,tx);});
        rt.frame(0.0);
        assert_eq!(rt.state.visible_games().len(),1);
        assert_eq!(rt.state.selected_id,first);
        rt.click("filter-issues");
        rt.frame(0.0);
        assert!(rt.state.visible_games().is_empty());
        rt.click("reset-library");
        rt.frame(0.0);
        assert_eq!(rt.state.visible_games().len(),4);
    }

    #[test]
    fn library_keyboard_marks_visible_games_and_preserves_hidden_marks() {
        let mut rt=runtime(fixtures::scene_populated);
        rt.click("mark-games");
        rt.frame(0.0);
        rt.click("filter-modded");
        rt.frame(0.0);
        rt.click("select-visible");
        rt.frame(0.0);
        assert_eq!(rt.state.selected_ids.len(),1);
        rt.click("filter-clean");
        rt.frame(0.0);
        rt.update(|_,tx|tx.focus("rail-search",false));
        rt.frame(0.0);
        for key in [Key::Down,Key::End] {
            rt.key(KeyEvent{key,mods:Mods::default()});
            rt.frame(0.0);
        }
        assert_eq!(rt.state.selected_game().unwrap().name,"Trepang2");
        rt.key(KeyEvent{key:Key::Command('a'),mods:Mods{ctrl:true,cmd:true,..Mods::default()}});
        rt.frame(0.0);
        assert_eq!(rt.state.selected_ids.len(),4);
        rt.key(KeyEvent{key:Key::Escape,mods:Mods::default()});
        rt.frame(0.0);
        assert!(!rt.state.marking);
        assert_eq!(rt.state.selected_ids.len(),1);
    }

    #[test]
    fn workbench_mark_and_library_filters_share_one_row_per_group() {
        let rt = runtime(fixtures::scene_populated);
        let elements = rt.elements();
        let mark=elements.iter().find(|e| e.key.as_deref()==Some("app-mark")).unwrap();
        assert_eq!(&mark.rect[2..], &[38.0,26.0]);

        let group = elements
            .iter()
            .find(|element| element.key.as_deref() == Some("rail-filters"))
            .expect("filter group");
        let mut right=group.rect[0];
        for key in ["filter-all","filter-modded","filter-clean","filter-issues"] {
            let rect=elements.iter().find(|e| e.key.as_deref()==Some(key)).unwrap().rect;
            assert!((rect[1]-group.rect[1]).abs()<1.0 && rect[0]>=right-0.5);
            right=rect[0]+rect[2];
        }
        assert!(right<=group.rect[0]+group.rect[2]+0.5);
        let all = elements
            .iter()
            .find(|element| element.key.as_deref() == Some("filter-all"))
            .expect("All filter");
        assert_eq!(all.help.as_deref(), Some("All: 4 games"));
    }

    #[test]
    fn discovery_review_and_progress_can_be_dismissed_without_writes() {
        let mut rt=runtime(fixtures::scene_populated);
        rt.click("refresh");rt.frame(0.0);
        assert_eq!(rt.state.panel,Some(state::Panel::Discovery));
        rt.click("source-add");rt.frame(0.0);
        assert_eq!(rt.state.panel,Some(state::Panel::AddGame));
        let mut rt=runtime(fixtures::scene_steam_review);
        rt.click("source-cancel");rt.frame(0.0);
        assert!(rt.state.sources.review.is_none());
        assert_eq!(rt.state.games.len(),4);
        let mut rt=runtime(fixtures::scene_refresh_progress);
        rt.click("hide-scan");rt.frame(0.0);
        assert!(rt.state.panel.is_none() && rt.state.scanning);
        assert!(rt.elements().iter().any(|e|e.key.as_deref()==Some("scan-progress")));
    }

    #[test]
    fn failed_refresh_keeps_the_last_library_and_active_draft() {
        let mut rt=runtime(fixtures::scene_quality);
        let before=rt.state.settings.form.clone();
        let selected=rt.state.selected_id.clone();
        rt.update(|s,tx| {
            s.panel=Some(state::Panel::Refreshing);
            sources::failed(s,"Disconnected library".into(),tx);
        });
        rt.frame(0.0);
        assert_eq!(rt.state.panel,Some(state::Panel::ScanResults));
        rt.click("source-cancel");rt.frame(0.0);
        assert_eq!(rt.state.selected_id,selected);
        assert_eq!(rt.state.settings.form,before);
        assert_eq!(rt.state.games.len(),4);
        assert!(rt.state.settings.dirty());
    }

    #[test]
    fn manual_folder_picker_rejects_launchers_and_paths_outside_the_root() {
        let mut rt=runtime(fixtures::scene_add_game);
        let original=rt.state.selected_id.clone();
        rt.click("manual-programs");
        pick(&mut rt,"Launcher.exe");
        rt.frame(0.0);
        assert!(rt.elements().iter().any(|e|e.text.as_deref().is_some_and(|t|t.contains("actual game program"))));
        edit_value(&mut rt,"new-exe","..\\Game.exe");
        assert!(rt.elements().iter().any(|e|e.text.as_deref().is_some_and(|t|t.contains("program found in this folder"))));
        rt.click("manual-cancel");rt.frame(0.0);
        assert_eq!(rt.state.selected_id,original);
        assert_eq!(rt.state.games.len(),4);
    }

    #[test]
    fn compatibility_tabs_filter_reports_and_return_to_the_same_game() {
        let mut rt=runtime(fixtures::scene_populated);
        let selected=rt.state.selected_id.clone();
        for key in ["compatibility","desk-Components","desk-Community","all-reports"] {
            if key=="all-reports" {reveal(&mut rt,key);}
            rt.click(key);rt.frame(0.0);
        }
        assert_eq!(rt.state.panel,Some(state::Panel::Reports));
        edit_value(&mut rt,"report-search","1091500");
        assert_eq!(rt.state.reports.matches().len(),1);
        rt.click("report-1091500");rt.frame(0.0);
        assert!(rt.elements().iter().any(|e|e.key.as_deref()==Some("1091500-note-text-0")));
        rt.click("desk-done");rt.frame(0.0);
        assert_eq!(rt.state.panel,Some(state::Panel::Community));
        rt.click("desk-Compatibility");rt.frame(0.0);
        rt.click("choose-executable");rt.frame(0.0);
        assert_eq!(rt.state.panel,Some(state::Panel::Executable));
        assert_eq!(rt.state.selected_id,selected);
    }

    #[test]
    fn update_confirmation_keeps_the_reviewed_proxy_and_returns_to_updates() {
        let mut rt=runtime(fixtures::scene_updates);
        rt.click("update-all");rt.frame(0.0);
        rt.click("confirm-updates");rt.frame(0.0);
        let batch=rt.state.bulk.as_ref().unwrap();
        assert_eq!(batch.mode,bulk_state::BulkMode::Update);
        assert_eq!(batch.ready(),1);
        assert_eq!(batch.rows[0].choice,"winmm.dll");
        assert_eq!(batch.rows[0].game.id,rt.state.games[0].id);
        rt.click("bulk-cancel");rt.frame(0.0);
        assert!(rt.state.bulk.is_none());
        assert_eq!(rt.state.panel,Some(state::Panel::Updates));
    }

    #[test]
    fn update_review_excludes_pinned_unsupported_and_newer_installs() {
        let mut rt=runtime(fixtures::scene_updates);
        let id=rt.state.games[0].id.clone();
        let pin=format!("pin-{id}");
        assert_eq!(updates::targets(&rt.state,true).len(),1);
        reveal(&mut rt,&pin);
        rt.click(&pin);rt.frame(0.0);
        assert!(updates::targets(&rt.state,true).is_empty());
        assert!(updates::targets(&rt.state,false).is_empty());
        rt.click(&pin);rt.frame(0.0);
        rt.click("update-all");rt.frame(0.0);
        assert_eq!(rt.state.panel,Some(state::Panel::ReviewUpdates));
        rt.click("cancel-updates");rt.frame(0.0);
        assert_eq!(rt.state.panel,Some(state::Panel::Updates));
        rt.click("automatic-updates");pick(&mut rt,"Off");rt.frame(0.0);
        assert!(!rt.state.prefs.automatic);
        rt.state.games[0].compat.has_opti_scaler=true;
        assert!(updates::targets(&rt.state,true).is_empty());
        rt.state.games[0].compat.has_opti_scaler=false;
        rt.state.games[0].install.as_mut().unwrap().version=Some("v2.0.0".into());
        assert!(updates::targets(&rt.state,true).is_empty());
        assert_eq!(rt.state.filter_count(state::RailFilter::Updates),0);
    }

    #[test]
    fn application_offer_can_be_reopened_and_drafts_block_restart() {
        let mut rt=runtime(fixtures::scene_application);
        rt.click("review-app");rt.frame(0.0);
        assert!(rt.state.app_update.is_some());
        rt.click("app-update-later");rt.frame(0.0);
        assert!(rt.state.app_update.is_none());
        assert_eq!(rt.state.panel,Some(state::Panel::Application));
        rt.state.settings.form.as_mut().unwrap().multiplier=6;
        rt.click("review-app");rt.frame(0.0);
        assert!(updates::restart_block(&rt.state).is_some());
        rt.click("panel-close");rt.frame(0.0);
        assert!(rt.state.settings.dirty());
        assert!(rt.state.app_update.is_none());
    }

    #[test]
    fn rejected_package_cannot_open_an_update_batch() {
        let mut rt=runtime(fixtures::scene_package_error);
        rt.click("update-all");rt.frame(0.0);
        assert_eq!(rt.state.panel,Some(state::Panel::Updates));
        rt.click("desk-Application");rt.frame(0.0);
        assert_eq!(rt.state.panel,Some(state::Panel::Application));
    }

    #[test]
    fn hardware_panel_shows_the_detected_driver_and_links_to_updates() {
        let mut rt=runtime(fixtures::scene_populated);
        rt.click("hardware");rt.frame(0.0);
        assert!(rt.elements().iter().any(|e|e.text.as_deref()==Some("Driver 621.01")));
        rt.click("hardware-updates");rt.frame(0.0);
        assert_eq!(rt.state.panel,Some(state::Panel::Updates));
    }

    #[test]
    fn community_note_source_is_inline_with_the_note() {
        let mut rt = runtime(fixtures::scene_populated);
        rt.click("notes");
        rt.frame(0.0);
        let elements = rt.elements();
        let note = elements
            .iter()
            .find(|element| element.key.as_deref() == Some("note-text-0"))
            .expect("inline note text");
        let note_text = note.text.as_deref().expect("note text");
        assert!(note_text.ends_with(" source"), "note must keep source inline: {note_text:?}");
        assert!(elements.iter().all(|element| element.key.as_deref() != Some("note-source-0")));
    }

    #[test]
    fn installation_review_lists_file_effects_and_keeps_settings() {
        let rt = runtime(fixtures::scene_install_replace);
        let elements = rt.elements();
        let title = elements
            .iter()
            .find(|element| element.text.as_deref() == Some("Review installation"))
            .expect("dialog title");
        let style = title.text_style.as_ref().expect("title style");
        assert_eq!(style.size, 21.0);
        assert_eq!(style.weight, 600.0);
        assert!(elements.iter().any(|e|e.text.as_deref()==Some("Replace")));
        assert!(elements
            .iter()
            .filter_map(|element| element.text.as_deref())
            .any(|text| text.contains("Settings, presets and logs")));
    }

    #[test]
    fn compact_wizard_keeps_its_footer_actions_on_screen() {
        let mut initial = UiState::new(None);
        fixtures::scene_compact_wizard(&mut initial);
        let mut rt = Runtime::new(
            initial,
            view::view,
            (960.0, 620.0),
            Env::new(true, 1.0),
        )
        .strict_keys(true);
        rt.frame(0.0);
        let elements = rt.elements();
        let next = elements
            .iter()
            .find(|element| element.key.as_deref() == Some("wizard-next"))
            .expect("Next button");
        assert!(next.rect[1] >= 0.0 && next.rect[1] + next.rect[3] <= 620.0, "compact wizard footer must not be clipped: {:?}", next.rect);
    }

    fn compact_dialog_scene(scene: fn(&mut UiState)) -> Runtime<UiState> {
        let mut initial = UiState::new(None);
        scene(&mut initial);
        initial.zoom = 1.75;
        let mut rt = Runtime::new(
            initial,
            view::view,
            (960.0, 620.0),
            Env::new(true, 1.0),
        )
        .strict_keys(true);
        rt.frame(0.0);
        rt.frame(0.0);
        rt
    }

    #[test]
    fn compact_dialogs_keep_their_actions_on_screen() {
        for (scene, key) in [
            (fixtures::scene_app_update as fn(&mut UiState), "app-update-install"),
            (fixtures::scene_install_undo, "install-dialog-confirm"),
            (fixtures::scene_manage, "install-card-install"),
            (fixtures::scene_programs, "install-card-install"),
            (fixtures::scene_files, "install-card-install"),
            (fixtures::scene_bulk_uninstall, "bulk-uninstall-start"),
            (fixtures::scene_bulk_install, "bulk-install-start"),
        ] {
            let rt = compact_dialog_scene(scene);
            let button = rt
                .elements()
                .into_iter()
                .find(|element| element.key.as_deref() == Some(key))
                .unwrap_or_else(|| panic!("missing {key}"));
            assert!(
                button.rect[1] >= 0.0 && button.rect[1] + button.rect[3] <= 620.0,
                "{key} is clipped at compact size: {:?}",
                button.rect
            );
        }
    }

    #[test]
    fn bundled_window_icon_is_valid_for_rune() {
        assert!(rune::set_app_icon(include_bytes!("../../icons/icon.png").to_vec()).is_ok());
        assert!(rune::set_app_icon_choice(rune::AppIcon::Bundle).is_ok());
    }

    #[test]
    fn rail_search_caret_is_vertically_centered_in_the_field() {
        let mut rt = runtime(fixtures::scene_populated);
        rt.update(|_, tx| tx.focus("rail-search", false));
        rt.frame(0.0);
        let field = rt
            .elements()
            .into_iter()
            .find(|element| element.key.as_deref() == Some("rail-search"))
            .expect("search field");
        let caret = field.caret.expect("focused search caret");
        let field_center = field.rect[1] + field.rect[3] / 2.0;
        let caret_center = caret[1] + caret[3] / 2.0;
        assert!(
            (caret_center - field_center).abs() <= 1.0,
            "search text must be vertically centered: field={:?} caret={:?}",
            field.rect,
            caret
        );
    }

    fn wizard_element(rt: &Runtime<UiState>, key: &str) -> rune::ElementInfo {
        rt.elements()
            .into_iter()
            .find(|element| element.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("missing {key}"))
    }

    fn wizard_advance(rt: &mut Runtime<UiState>, times: usize) {
        for _ in 0..times {
            rt.click("wizard-next");
            rt.frame(0.0);
            for _ in 0..24 {
                rt.frame(1.0 / 60.0);
            }
        }
    }

    #[test]
    fn wizard_multiplier_cards_share_equal_widths_and_image_step_fits_content() {
        let mut rt = runtime(fixtures::scene_wizard);
        wizard_advance(&mut rt, 1);
        assert_eq!(rt.state.settings.editor.guide.as_ref().unwrap().step, wizard_state::WizardStep::Multiplier);
        let cards: Vec<rune::ElementInfo> = (2..=6)
            .map(|value| wizard_element(&rt, &format!("settings-multiplier-{value}")))
            .collect();
        let width = cards[0].rect[2];
        assert!(cards.iter().all(|card| (card.rect[2] - width).abs() <= 0.2), "multiplier cards must be equal grid columns: {:?}", cards.iter().map(|c| c.rect).collect::<Vec<_>>());
        assert!(cards.iter().all(|card| (card.rect[1] - cards[0].rect[1]).abs() <= 0.2 && (card.rect[3] - cards[0].rect[3]).abs() <= 0.2));

        wizard_advance(&mut rt, 3);
        assert_eq!(rt.state.settings.editor.guide.as_ref().unwrap().step, wizard_state::WizardStep::Quality);
        wizard_advance(&mut rt, 1);
        assert_eq!(rt.state.settings.editor.guide.as_ref().unwrap().step, wizard_state::WizardStep::Image);
        let dialog = wizard_element(&rt, "settings-view");
        let next = wizard_element(&rt, "wizard-next");
        let last_row = wizard_element(&rt, "settings-dlss-rr-6");
        assert!(dialog.rect[1] >= 0.0 && dialog.rect[1] + dialog.rect[3] <= 780.0);
        assert!(dialog.rect[3] >= 560.0, "image models step should fill the workbench: {:?}", dialog.rect);
        assert!(last_row.rect[1] + last_row.rect[3] < next.rect[1], "the last image model row must clear the footer: {:?} vs {:?}", last_row.rect, next.rect);
        assert!(rt.elements().iter().any(|element| element.text.as_deref().is_some_and(|text| text.starts_with("Super Resolution supports"))));
    }

    #[test]
    fn dynamic_mode_target_step_replaces_multiplier_and_keeps_controls_visible() {
        let mut rt = runtime(fixtures::scene_wizard);
        rt.click("settings-mode-dynamic");
        rt.frame(0.0);
        rt.frame(0.0);
        assert_eq!(rt.state.settings.form.as_ref().unwrap().mode, "dynamic");
        wizard_advance(&mut rt, 1);
        assert_eq!(rt.state.settings.editor.guide.as_ref().unwrap().step, wizard_state::WizardStep::Target);
        let elements = rt.elements();
        assert!(elements.iter().any(|element| element.key.as_deref() == Some("settings-lock-refresh-switch")));
        assert!(elements.iter().any(|element| element.key.as_deref() == Some("input-custom-fps")));
        assert!(!elements.iter().any(|element| element.key.as_deref() == Some("settings-multiplier-2")));
        let next = wizard_element(&rt, "wizard-next");
        assert!(next.rect[1] + next.rect[3] <= 780.0);
    }

    #[test]
    fn compact_wizard_scroll_reaches_the_image_models_and_keeps_the_footer() {
        let mut rt = compact_dialog_scene(fixtures::scene_compact_wizard);
        wizard_advance(&mut rt, 5);
        assert_eq!(rt.state.settings.editor.guide.as_ref().unwrap().step, wizard_state::WizardStep::Image);
        let before = wizard_element(&rt, "settings-dlss-rr-6");
        let next_before = wizard_element(&rt, "wizard-next");
        assert!(before.rect[1] + before.rect[3] > next_before.rect[1], "the compact step should start scrolled to the top");
        rt.update(|_, tx| tx.scroll_key_to("settings-dlss-rr-6", 8.0));
        rt.frame(0.0);
        rt.frame(0.0);
        let after = wizard_element(&rt, "settings-dlss-rr-6");
        let next = wizard_element(&rt, "wizard-next");
        assert!(after.rect[1] < before.rect[1] - 50.0, "wheel/scroll should move the step content");
        assert!(after.rect[1] + after.rect[3] <= next.rect[1], "the last image row should be reachable above the footer");
        assert!(next.rect[1] + next.rect[3] <= 620.0);
    }

    #[test]
    fn scene_feed_games_are_compatible_and_recommend_the_streamline_runtime() {
        let mut state = UiState::new(None);
        fixtures::scene_scene_feed(&mut state);
        assert_eq!(state.selected_game().map(|game| game.compat.state.as_str()), Some("scene-feed"));
        assert!(state.install_streamline);
        state.filter = state::RailFilter::Supported;
        assert!(state.visible_games().iter().any(|game| game.name == "Monster Hunter Wilds"));
        state.filter = state::RailFilter::SceneFeed;
        let visible = state.visible_games();
        assert_eq!(visible.len(), 1);
        assert_eq!(visible[0].name, "Monster Hunter Wilds");
        assert_eq!(state.filter_count(state::RailFilter::SceneFeed), 1);
        let mut rtx = state.scan.take().unwrap();
        rtx.gpu.max_multiplier = 0;
        rtx.gpu.family = "other".into();
        state.scan = Some(rtx);
        assert!(!state.scene_runtime_recommended(state.selected_game().unwrap()));
    }

    #[test]
    fn scene_feed_install_checkbox_and_settings_toggles_respond_to_clicks() {
        let mut rt = runtime(fixtures::scene_scene_feed);
        assert!(rt.state.install_streamline);
        rt.click("game-install");
        rt.frame(0.0);
        reveal(&mut rt,"install-streamline-toggle");
        rt.click("install-streamline-toggle");
        rt.frame(0.0);
        assert!(!rt.state.install_streamline);

        let mut rt = runtime(fixtures::scene_scene_feed_settings);
        reveal(&mut rt, "settings-scene-enabled-switch");
        rt.click("settings-scene-enabled-switch");
        rt.frame(0.0);
        assert!(!rt.state.settings.form.as_ref().unwrap().scene_feed_enabled);
        assert!(rt.state.settings.dirty());
        rt.click("settings-scene-enabled-switch");
        rt.frame(0.0);
        assert!(rt.state.settings.form.as_ref().unwrap().scene_feed_enabled);
        reveal(&mut rt, "settings-scene-vulkan-switch");
        assert!(rt.state.settings.form.as_ref().unwrap().scene_feed_bridge_vulkan);
        rt.click("settings-scene-vulkan-switch");
        rt.frame(0.0);
        assert!(!rt.state.settings.form.as_ref().unwrap().scene_feed_bridge_vulkan);
        assert!(rt.state.settings.dirty());
        reveal(&mut rt, "settings-scene-mip");
        rt.click("settings-scene-mip");
        rt.frame(0.0);
        assert!(rt.state.picker.is_some(), "the mip bias picker opens");
        rt.key(KeyEvent{key:Key::Escape,mods:Mods::default()});rt.frame(0.0);
        assert!(rt.state.picker.is_none());
        reveal(&mut rt, "settings-scene-game-speed-switch");
        rt.click("settings-scene-game-speed-switch");
        rt.frame(0.0);
        assert!(!rt.state.settings.form.as_ref().unwrap().scene_feed_game_speed);
    }

    #[test]
    fn dlss5_use_and_delete_require_confirmation_and_leave_saved_settings_alone() {
        let mut rt=runtime(fixtures::scene_looks);
        let saved=rt.state.settings.saved.clone();
        rt.state.settings.form.as_mut().unwrap().multiplier=5;
        rt.frame(0.0);
        for key in ["preset-use-0","look-cancel","preset-delete-0","look-cancel"] {
            rt.click(key);
            rt.frame(0.0);
        }
        assert_eq!(rt.state.settings.presets.len(),2);
        assert!(rt.state.settings.editor.presets);
        for key in ["preset-use-0","look-confirm"] {rt.click(key);rt.frame(0.0);}
        let draft=rt.state.settings.form.as_ref().unwrap();
        assert_eq!((draft.dlss5_model,draft.multiplier),(1,5));
        assert_eq!(draft.dlss5_overall_intensity,0.75);
        assert_eq!(rt.state.settings.saved,saved);
        assert!(!rt.state.settings.editor.presets);
        let before=rt.state.settings.form.clone();
        for key in ["look-presets","preset-delete-0","look-confirm"] {rt.click(key);rt.frame(0.0);}
        assert_eq!(rt.state.settings.presets.len(),1);
        assert_eq!(rt.state.settings.form,before);
        rt.click("settings-revert");
        rt.frame(0.0);
        assert_eq!(rt.state.settings.form,saved);
    }

    #[test]
    fn dlss5_mod_dialog_keeps_multiline_input_separate_from_the_profile() {
        let mut rt=runtime(fixtures::scene_looks);
        let saved=rt.state.settings.saved.clone();
        rt.click("dlss5-from-mods");
        rt.frame(0.0);
        let source="[RenoDX.DLSS5]\nNRStyle=2\nNRLocalStructure=1.25";
        edit_value(&mut rt,"look-source",source);
        assert_eq!(rt.state.settings.mod_source.text.text,source);
        rt.click("look-cancel");
        rt.frame(0.0);
        assert_eq!(rt.state.settings.form,saved);
        rt.click("dlss5-from-mods");
        rt.frame(0.0);
        assert!(rt.state.settings.mod_source.text.text.is_empty());
        rt.click("look-confirm");
        rt.frame(0.0);
        assert_eq!(rt.state.panel,Some(state::Panel::Look(looks::Dialog::Mods)));
    }

    #[test]
    fn dlss5_presets_offer_use_and_from_mods_actions() {
        let mut rt = runtime(fixtures::scene_dlss5);
        rt.click("look-presets");
        rt.frame(0.0);
        reveal(&mut rt, "dlss5-from-mods");
        let elements = rt.elements();
        assert!(elements.iter().any(|element| element.key.as_deref() == Some("preset-use-0")), "saved presets have a Use button");
        assert!(elements.iter().any(|element| element.key.as_deref() == Some("preset-use-1")));
        let from_mods = elements
            .iter()
            .find(|element| element.key.as_deref() == Some("dlss5-from-mods"))
            .expect("From mods button");
        assert!(from_mods.rect[1] + from_mods.rect[3] <= 780.0, "From mods is reachable above the footer: {:?}", from_mods.rect);
        let tree = rt.accessibility_tree();
        assert!(tree.nodes.iter().any(|(_, node)| node.label() == Some("From mods")));
        assert!(tree.nodes.iter().any(|(_, node)| node.label() == Some("Use")));
    }

    #[test]
    fn a_cold_scan_shows_its_stage_and_a_partial_progress_bar() {
        let rt = runtime(fixtures::scene_scanning);
        let elements = rt.elements();
        let fill = elements
            .iter()
            .find(|element| element.key.as_deref() == Some("loading-progress-fill"))
            .expect("loading progress fill");
        let track = elements
            .iter()
            .find(|element| element.key.as_deref() == Some("loading-progress"))
            .expect("loading progress track");
        assert!(fill.rect[2] > 0.0 && fill.rect[2] < track.rect[2], "fill {:?} track {:?}", fill.rect, track.rect);
        assert!((fill.rect[2] / track.rect[2] - 128.0 / 636.0).abs() < 0.01);
        assert!(elements.iter().any(|element| element.text.as_deref() == Some("Inspecting installed games")));
        assert!(elements.iter().any(|element| element.text.as_deref() == Some("128 / 636")));

        let refreshing = runtime(fixtures::scene_refreshing);
        let strip_fill = refreshing
            .elements()
            .into_iter()
            .find(|element| element.key.as_deref() == Some("scan-progress-fill"))
            .expect("refresh progress fill");
        assert!(strip_fill.rect[2] > 0.0);
        assert!(refreshing.state.games.len() == 4, "cached rows remain visible during a refresh");
    }

    #[test]
    fn finishing_a_background_scan_keeps_the_selected_game_and_unsaved_form() {
        let mut state = UiState::new(None);
        fixtures::scene_filtered(&mut state);
        let selected = state.selected_id.clone().unwrap();
        let form = state.settings.form.as_mut().unwrap();
        form.pinned_fps = !form.pinned_fps;
        let edited = state.settings.form.clone().unwrap();
        state.scanning = true;
        state.scan_progress = Some(crate::model::ScanProgress::counted("Inspecting installed games", 10, 20));
        state.apply_refresh(fixtures::sample_scan());
        assert_eq!(state.selected_id.as_deref(), Some(selected.as_str()));
        assert_eq!(state.settings.form.as_ref(), Some(&edited));
        assert!(!state.scanning);
        assert!(state.scan_progress.is_none());
    }

    #[test]
    fn ea_wrc_with_duplicate_launcher_names_renders_without_panicking() {
        let mut rt = runtime(fixtures::scene_ea_wrc);
        rt.click("executable");
        rt.frame(0.0);
        assert_eq!(rt.state.selected_game().map(|game| game.name.as_str()), Some("EA SPORTS\u{2122} WRC"));
        let trees = rt.elements();
        assert!(trees.iter().filter(|element| element.key.as_deref().is_some_and(|key| key.starts_with("exe-"))).count() >= 4);
    }
}
