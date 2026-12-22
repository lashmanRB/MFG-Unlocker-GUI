mod format;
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
#[allow(dead_code)]
mod notes;
mod placement;
mod prefs;
mod state;
mod settings_state;
mod settings_view;
mod theme;
mod view;
mod widgets;

use rune::{App, AppSpec, ImageCache, KeyEvent, Tx, Waker};

use state::{LoadPhase, UiState};

const FONTS: &[&[u8]] = &[
    include_bytes!("../../assets/fonts/Geist.ttf"),
    include_bytes!("../../assets/fonts/JetBrainsMono.ttf"),
];

fn on_key_capture(state: &mut UiState, event: &KeyEvent, _tx: &mut Tx) -> bool {
    if settings_state::capture_key(state, event, _tx) {
        return true;
    }
    let primary = event.mods.ctrl || event.mods.cmd;
    if primary && !event.mods.alt {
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
    spec.families = ("Geist", "JetBrains Mono");
    spec.setup = Some(setup);
    spec.poll = Some(state::poll);
    spec.scenes = &[
        ("loading", scene_loading),
        ("scanning", fixtures::scene_scanning),
        ("refreshing", fixtures::scene_refreshing),
        ("error", scene_error),
        ("empty", scene_no_steam),
        ("populated", fixtures::scene_populated),
        ("update-available", fixtures::scene_update_available),
        ("install-replace", fixtures::scene_install_replace),
        ("install-undo", fixtures::scene_install_undo),
        ("proxy-menu", fixtures::scene_proxy_menu),
        ("settings", fixtures::scene_filtered),
        ("dlss5", fixtures::scene_dlss5),
        ("diagnostics", fixtures::scene_diagnostics),
        ("bulk-install", fixtures::scene_bulk_install),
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

    fn reveal(rt: &mut Runtime<UiState>, key: &str) {
        rt.update(|_, tx| tx.scroll_key_to(key, 60.0));
        rt.frame(0.0);
        rt.frame(0.0);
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
    fn installed_game_locks_the_executable_choice_until_undo() {
        let mut rt = runtime(fixtures::scene_filtered);
        assert!(rt.state.selected_game().unwrap().install.is_some());
        let before = rt.state.selected_exe.clone();
        rt.state.tab = state::WorkspaceTab::Overview;
        rt.frame(0.0);
        let launcher = format!("exe-{}", rt.state.selected_game().unwrap().exe_candidates[1].path);
        reveal(&mut rt, &launcher);
        rt.click(&launcher);
        rt.frame(0.0);
        assert_eq!(rt.state.selected_exe, before);
    }

    #[test]
    fn toggle_marks_settings_dirty_and_revert_restores_them() {
        let mut rt = runtime(fixtures::scene_filtered);
        let before = rt.state.settings.form.clone().unwrap();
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
    fn keybind_accepts_mouse_side_button() {
        let mut rt = runtime(fixtures::scene_filtered);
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
    fn install_dialog_closes_on_cancel_and_returns_focus() {
        let mut rt = runtime(fixtures::scene_install_undo);
        assert_eq!(rt.state.install_dialog, state::InstallDialogMode::Undo);
        rt.click("install-dialog-cancel");
        rt.frame(0.0);
        assert_eq!(rt.state.install_dialog, state::InstallDialogMode::None);
        assert_eq!(rt.presented_focus_key(), Some("game-undo"));
    }

    #[test]
    fn proxy_dropdown_opens_and_selects_a_proxy() {
        let mut rt = runtime(fixtures::scene_populated);
        rt.click("proxy-trigger");
        rt.frame(0.0);
        assert!(rt.state.proxy_menu_open);
        let elements = rt.elements();
        let trigger = elements
            .iter()
            .find(|element| element.key.as_deref() == Some("proxy-trigger"))
            .expect("proxy trigger");
        let menu = elements
            .iter()
            .find(|element| element.key.as_deref() == Some("proxy-menu"))
            .expect("proxy menu");
        assert!(menu.rect[1] >= trigger.rect[1] + trigger.rect[3], "proxy menu must sit below its trigger, not at the window origin: {:?} vs {:?}", menu.rect, trigger.rect);
        assert!((menu.rect[0] - trigger.rect[0]).abs() <= 1.0, "proxy menu must align with its trigger");
        let tree = rt.accessibility_tree();
        assert!(tree.nodes.iter().any(|(_, node)| node.label() == Some("version.dll")));
        rt.click("proxy-option-version.dll");
        rt.frame(0.0);
        assert_eq!(rt.state.dll_name, "version.dll");
        assert!(!rt.state.proxy_menu_open);
    }

    #[test]
    fn wizard_changes_visible_steps_with_mode_and_resets_to_recommended() {
        let mut rt = runtime(fixtures::scene_wizard);
        assert!(rt.state.wizard.is_some());
        assert_eq!(rt.state.wizard.as_ref().unwrap().step, wizard_state::WizardStep::Mode);
        rt.click("wizard-mode-dynamic");
        rt.frame(0.0);
        assert_eq!(rt.state.wizard.as_ref().unwrap().draft.as_ref().unwrap().mode, "dynamic");
        rt.click("wizard-next");
        rt.frame(0.0);
        assert_eq!(rt.state.wizard.as_ref().unwrap().step, wizard_state::WizardStep::Target);
        rt.click("wizard-reset");
        rt.frame(0.0);
        let wizard = rt.state.wizard.as_ref().unwrap();
        assert_eq!(wizard.step, wizard_state::WizardStep::Mode);
        assert_eq!(wizard.draft.as_ref().unwrap().mode, "follow");
        assert_eq!(wizard.draft.as_ref().unwrap().multiplier, 2);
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
    fn wizard_summary_is_rendered_and_close_returns_to_settings() {
        let mut rt = runtime(fixtures::scene_wizard_summary);
        assert_eq!(rt.state.wizard.as_ref().unwrap().step, wizard_state::WizardStep::Summary);
        let tree = rt.accessibility_tree();
        assert!(tree.nodes.iter().any(|(_, node)| node.label() == Some("Save settings")));
        let save = rt
            .elements()
            .into_iter()
            .find(|element| element.key.as_deref() == Some("wizard-save"))
            .expect("Save settings button");
        assert!(save.rect[1] + save.rect[3] <= 780.0, "summary footer must stay on screen: {:?}", save.rect);
        rt.click("wizard-close-x");
        rt.frame(0.0);
        assert!(rt.state.wizard.is_none());
    }

    #[test]
    fn zoom_label_is_centered_and_opens_the_old_preset_menu() {
        let mut rt = runtime(fixtures::scene_populated);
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
        let menu = rt.popup_menu().expect("zoom preset menu");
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
        rt.resolve_popup(Some("125")).unwrap();
        rt.frame(0.0);
        assert!((rt.state.zoom - 1.25).abs() < 0.001);

        rt.click("zoom-percent");
        rt.frame(0.0);
        assert!((rt.state.zoom - 1.25).abs() < 0.001, "clicking the percentage must open the menu, not reset it");
        rt.resolve_popup(Some("reset")).unwrap();
        rt.frame(0.0);
        assert!((rt.state.zoom - 1.0).abs() < 0.001);
    }

    #[test]
    fn app_mark_filter_frame_and_help_texts_are_restored() {
        let rt = runtime(fixtures::scene_populated);
        let elements = rt.elements();
        let bar_keys = ["app-mark-top", "app-mark-middle", "app-mark-bottom"];
        let mut bars = Vec::new();
        for key in bar_keys {
            let bar = elements
                .iter()
                .find(|element| element.key.as_deref() == Some(key))
                .unwrap_or_else(|| panic!("missing {key}"));
            bars.push(bar.rect);
        }
        assert!(bars[0][0] < bars[1][0] && bars[1][0] < bars[2][0]);
        assert!(bars[0][1] < bars[1][1] && bars[1][1] < bars[2][1]);
        assert!(bars.iter().all(|rect| (rect[2] - 10.35).abs() < 0.1 && (rect[3] - 5.4).abs() < 0.1));

        let group = elements
            .iter()
            .find(|element| element.key.as_deref() == Some("rail-filters"))
            .expect("filter group");
        assert!(group.border_color.is_some(), "filter group needs its enclosing border");
        let all = elements
            .iter()
            .find(|element| element.key.as_deref() == Some("filter-all"))
            .expect("All filter");
        assert!(all.rect[0] > group.rect[0] && all.rect[1] > group.rect[1]);
        assert_eq!(all.help.as_deref(), Some("All: 4 games"));
    }

    #[test]
    fn community_note_source_is_inline_with_the_note() {
        let rt = runtime(fixtures::scene_populated);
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
    fn install_dialog_uses_old_title_weight_and_plain_paragraphs() {
        let rt = runtime(fixtures::scene_install_replace);
        let elements = rt.elements();
        let title = elements
            .iter()
            .find(|element| element.text.as_deref() == Some("Replace the installed mod"))
            .expect("dialog title");
        let style = title.text_style.as_ref().expect("title style");
        assert_eq!(style.size, 13.0);
        assert_eq!(style.weight, 600.0);
        assert!(elements
            .iter()
            .filter_map(|element| element.text.as_deref())
            .all(|text| !text.starts_with('•')), "the old install dialog uses plain paragraphs, not bullets");
        assert!(elements
            .iter()
            .filter_map(|element| element.text.as_deref())
            .any(|text| text.contains("RTXMFG-Universal.json")));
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
        assert_eq!(rt.state.wizard.as_ref().unwrap().step, wizard_state::WizardStep::Multiplier);
        let cards: Vec<rune::ElementInfo> = (2..=6)
            .map(|value| wizard_element(&rt, &format!("wizard-multiplier-{value}")))
            .collect();
        let width = cards[0].rect[2];
        assert!(cards.iter().all(|card| (card.rect[2] - width).abs() <= 0.2), "multiplier cards must be equal grid columns: {:?}", cards.iter().map(|c| c.rect).collect::<Vec<_>>());
        assert!(cards.iter().all(|card| (card.rect[1] - cards[0].rect[1]).abs() <= 0.2 && (card.rect[3] - cards[0].rect[3]).abs() <= 0.2));

        wizard_advance(&mut rt, 3);
        assert_eq!(rt.state.wizard.as_ref().unwrap().step, wizard_state::WizardStep::Image);
        let dialog = wizard_element(&rt, "wizard-dialog");
        let next = wizard_element(&rt, "wizard-next");
        let last_row = wizard_element(&rt, "wizard-rr-6");
        assert!(dialog.rect[1] >= 0.0 && dialog.rect[1] + dialog.rect[3] <= 780.0);
        assert!(dialog.rect[3] >= 590.0, "image models step should grow to show every preset: {:?}", dialog.rect);
        assert!(last_row.rect[1] + last_row.rect[3] < next.rect[1], "the last image model row must clear the footer: {:?} vs {:?}", last_row.rect, next.rect);
        assert!(rt.elements().iter().any(|element| element.text.as_deref().is_some_and(|text| text.starts_with("Both apply live"))));
    }

    #[test]
    fn dynamic_mode_target_step_replaces_multiplier_and_keeps_controls_visible() {
        let mut rt = runtime(fixtures::scene_wizard);
        rt.click("wizard-mode-dynamic");
        rt.frame(0.0);
        rt.frame(0.0);
        assert_eq!(rt.state.wizard.as_ref().unwrap().draft.as_ref().unwrap().mode, "dynamic");
        wizard_advance(&mut rt, 1);
        assert_eq!(rt.state.wizard.as_ref().unwrap().step, wizard_state::WizardStep::Target);
        let elements = rt.elements();
        assert!(elements.iter().any(|element| element.key.as_deref() == Some("wizard-lock-switch")));
        assert!(elements.iter().any(|element| element.key.as_deref() == Some("wizard-custom-fps")));
        assert!(!elements.iter().any(|element| element.key.as_deref() == Some("wizard-multiplier-2")));
        let next = wizard_element(&rt, "wizard-next");
        assert!(next.rect[1] + next.rect[3] <= 780.0);
    }

    #[test]
    fn compact_wizard_scroll_reaches_the_image_models_and_keeps_the_footer() {
        let mut rt = compact_dialog_scene(fixtures::scene_compact_wizard);
        wizard_advance(&mut rt, 4);
        assert_eq!(rt.state.wizard.as_ref().unwrap().step, wizard_state::WizardStep::Image);
        let before = wizard_element(&rt, "wizard-rr-6");
        let next_before = wizard_element(&rt, "wizard-next");
        assert!(before.rect[1] + before.rect[3] > next_before.rect[1], "the compact step should start scrolled to the top");
        rt.update(|_, tx| tx.scroll_key_to("wizard-rr-6", 60.0));
        rt.frame(0.0);
        rt.frame(0.0);
        let after = wizard_element(&rt, "wizard-rr-6");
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
        assert!(rt.popup_menu().is_some(), "the mip bias picker opens");
        reveal(&mut rt, "settings-scene-game-speed-switch");
        rt.click("settings-scene-game-speed-switch");
        rt.frame(0.0);
        assert!(!rt.state.settings.form.as_ref().unwrap().scene_feed_game_speed);
    }

    #[test]
    fn dlss5_presets_offer_use_and_from_mods_actions() {
        let mut rt = runtime(fixtures::scene_dlss5);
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
        let rt = runtime(fixtures::scene_ea_wrc);
        assert_eq!(rt.state.selected_game().map(|game| game.name.as_str()), Some("EA SPORTS\u{2122} WRC"));
        let trees = rt.elements();
        assert!(trees.iter().filter(|element| element.key.as_deref().is_some_and(|key| key.starts_with("exe-"))).count() >= 4);
    }
}
