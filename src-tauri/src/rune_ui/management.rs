use rune::{col, el, row, text, El};
use super::desk::{self, Desk, entry, group, separator, value};
use super::state::{InstallDialogMode, Panel, UiState};
use super::theme::{danger, ink, muted, second, success, warn, BODY};
use super::{dashboard, diagnostics_state, icons, widgets};
use widgets::ButtonKind::{Danger, Ghost, Primary, Secondary};

fn progress(s: &UiState, step: usize, width: f32, height: f32) -> El {
    let Some(game) = s.selected_game() else {return el()};
    let (title, steps): (&str, &[&str]) = match s.install_dialog {
        InstallDialogMode::Undo => ("Uninstalling mod", &["Check ownership and remove tracked files", "Read the game folder again"]),
        InstallDialogMode::Restore => ("Restoring previous build", &["Verify and restore the saved build", "Read the game folder again"]),
        _ => ("Installing mod", &["Verify the release package", "Check folder and file ownership", "Stage and verify the new files", "Replace the tracked files", "Confirm the final file list"]),
    };
    let mut list = group(s).key("install-stages");
    for (index, label) in steps.iter().enumerate() {
        if index > 0 {list = list.child(separator());}
        let (icon,status,color) = if index < step {(icons::CIRCLECHECK,"Done",success())}
            else if index == step {(icons::LOADERCIRCLE,"In progress",second())}
            else {(desk::CLOCK,"Waiting",muted())};
        list = list.child(entry(icon,label,"",value(status,color)).key(format!("install-step-{index}")));
    }
    let footer = row().w_full().items_center().justify_between()
        .child(text("Keep the game closed until this finishes.").font(BODY).color(muted()).shrink().wrap())
        .child(value(format!("{} of {}",step+1,steps.len()),second()));
    Desk {title, icon: icons::PACKAGE, subtitle: game.name.clone(), origin: "game-install", tabs: None, body:list, footer}.show(s,width,height)
}

fn stopped(s: &UiState, error: &str, width: f32, height: f32) -> El {
    let Some(game) = s.selected_game() else {return el()};
    let prior = game.install.as_ref().map_or_else(|| "No mod installed".into(), |i| {
        format!("{} / {}",i.version.as_deref().unwrap_or("Unknown version"),i.dll_name)
    });
    let body = col().gap(16.0).child(desk::result("Operation stopped",error,warn()))
        .child(group(s).child(entry(icons::PACKAGE,"Before this operation",&prior,el()))
            .child(separator()).child(entry(icons::FOLDER,"Original location",&game.work_dir,el())));
    let mut footer = row().w_full().items_center().justify_end().gap(9.0)
        .child(widgets::button("install-recovery-back","Back",Secondary,false,false).h(38.0).px(16.0).autofocus().on_press(UiState::cancel_install_dialog));
    let install = s.install_dialog == InstallDialogMode::Replace;
    if install && (s.updates.package_error.is_some() || s.release.is_none() || s.release_failed || error.contains("cached mod DLL") || error.contains("release changed")) {
        footer = footer.child(widgets::button("install-updates","Updates",Primary,false,false).h(38.0).px(16.0).on_press(|s: &mut UiState| {
            s.cancel_install_dialog();
            super::install_panel::discard(s);
            s.panel = Some(Panel::Updates);
        }));
    } else if !error.contains("Recovery files kept") {
        let blocked = s.scanning || s.auto_update_busy || s.settings.saving || s.applying_exe || install && !s.proxy_available();
        footer = footer.child(widgets::button("install-retry","Retry",Primary,false,blocked).h(38.0).px(16.0)
            .on_press(move |s: &mut UiState| if install {s.start_install()} else {s.start_undo()}));
    }
    Desk {title:"Installation", icon:icons::TRIANGLEALERT, subtitle:game.name.clone(), origin:"game-install", tabs:None,body,footer}.show(s,width,height)
}

fn installed(s: &UiState, width: f32, height: f32) -> El {
    let Some(game) = s.selected_game() else {return el()};
    let Some(info) = &game.install else {return el()};
    let ready = s.settings.game_id == s.selected_id && !s.settings.loading && s.settings.form.is_some() && !s.settings.saving;
    let mut body = col().gap(14.0).child(desk::result("Mod installed", "Set up frame generation now or open Game settings later.",success()))
        .child(group(s).child(entry(icons::PLUG,&info.dll_name,&game.work_dir,value(info.version.as_deref().unwrap_or("Installed"),success()))));
    if let Some(error) = &s.settings.error {body=body.child(super::settings_view::notice(error.clone()));}
    let footer = row().w_full().items_center().gap(9.0)
        .child(widgets::button("installed-undo","Undo install",Ghost,false,s.auto_update_busy).h(38.0).on_press(UiState::request_undo))
        .child(el().grow(1.0))
        .child(widgets::button("installed-done","Done",Secondary,false,false).h(38.0).px(16.0).on_press(UiState::cancel_install_dialog))
        .child(widgets::button("installed-guide",if s.settings.loading {"Reading settings..."} else {"Guided setup"},Primary,false,!ready).h(38.0).px(16.0)
            .on_press(|s: &mut UiState| {
                s.cancel_install_dialog();
                s.search.replace_text("");
                s.filter = super::state::RailFilter::All;
                s.compatibility = super::state::RailFilter::All;
                super::wizard_state::open(s);
            }));
    Desk {title:"Installation",icon:icons::PACKAGE,subtitle:game.name.clone(),origin:"game-install",tabs:None,body,footer}.show(s,width,height)
}

pub(super) fn review(s: &UiState, width: f32, height: f32) -> El {
    if let Some(step) = s.install_busy {return progress(s,step,width,height);}
    if s.install_dialog == InstallDialogMode::Installed {return installed(s,width,height);}
    if let Some(error) = &s.install_error {return stopped(s,error,width,height);}
    let Some(game) = s.selected_game() else {return el()};
    let installed = game.install.as_ref();
    let previous = installed.and_then(|i| i.previous.as_ref());
    let old = previous.and_then(|p| p.version.as_deref()).unwrap_or("previous build");
    let current = installed.and_then(|i| i.version.as_deref()).unwrap_or("the installed build");
    let tag = s.release.as_ref().map_or("cached build", |r| r.tag.as_str());
    let remove = s.install_dialog == InstallDialogMode::Undo;
    let restore = s.install_dialog == InstallDialogMode::Restore;
    let switching = !remove && !restore && s.plan.target.is_some() && installed.is_some();
    let folder = s.plan.folder(game);
    let same = folder == std::path::Path::new(&game.work_dir);
    let replace = same && installed.is_some_and(|i|i.dll_name.eq_ignore_ascii_case(&s.dll_name));
    let (title, label, detail) = if remove {
        ("Uninstall mod?".into(), "Uninstall".into(), "Remove the tracked mod files. The game itself stays installed.".into())
    } else if restore {
        (format!("Restore {old}?"), format!("Restore {old}"), "The game will still be modded. You can update it again later.".into())
    } else if switching {
        ("Switch executable?".into(), "Switch and reinstall".into(), "Uninstall the old copy first, then select the new program and reinstall. Neither executable changes.".into())
    } else if installed.is_none() {
        ("Install mod?".into(), "Install mod".into(), "The mod goes beside the selected executable. Close the game first.".into())
    } else if super::updates::outdated(game, tag) {
        (format!("Update to {tag}?"), "Update mod".into(), format!("Replace {current} with {tag}."))
    } else if s.needs_replace() {
        ("Apply installation changes?".into(), "Apply changes".into(), "Review which files will change beside the selected executable.".into())
    } else {
        ("Reinstall mod?".into(), "Reinstall".into(), "Replace the mod with the same build. Your settings and logs stay in place.".into())
    };
    let mut body = col().gap(15.0).child(desk::result(&title, &detail, if remove {warn()} else {second()}));
    let mut files = group(s);
    let mut effect = |icon: &str, file: &str, hint: &str, action: &str, color| {
        files = std::mem::replace(&mut files, el()).child(entry(icon, file, hint, value(action, color))).child(separator());
    };
    let mut blocked = s.scanning || s.auto_update_busy || s.install_busy.is_some() || s.applying_exe;
    if let Some(message)=super::updates::activity(s).filter(|_|blocked) {
        body=body.child(super::updates::indicator(message));
    }
    if remove || restore {
        blocked |= installed.is_none() || restore && previous.is_none();
        if let Some(i) = installed {
            if remove {
                effect(icons::TRASH, &i.dll_name, &game.work_dir, "Remove", danger());
                if let Some(name) = &i.bink_backup {
                    effect(icons::UNDO2, &i.dll_name, &format!("Put back the original game library from {name}."), "Restore", second());
                }
            } else {
                effect(icons::UNDO2, &i.dll_name, &format!("Replace {current} with the saved {old} build in {}.", game.work_dir), "Restore", second());
            }
            if i.streamline {effect(icons::FOLDEROPEN, "RTXMFG-Streamline", "Only the runtime added by the app.", "Remove", danger());}
        }
    } else {
        blocked |= !s.proxy_available() || s.updates.package_error.is_some() || s.release.is_none() || s.plan.selected(game).is_none();
        if let Some(i) = installed {
            if !replace {
                effect(icons::TRASH,&i.dll_name,&game.work_dir,"Remove",danger());
                if let Some(name) = &i.bink_backup {
                    effect(icons::UNDO2,&i.dll_name,&format!("Put back the original game library from {name}."),"Restore",second());
                }
            }
            if i.streamline && (!same || !s.install_streamline) {
                effect(icons::FOLDER,"RTXMFG-Streamline",&format!("Only the runtime added by the app in {}.",game.work_dir),"Remove",danger());
            }
        }
        if let Some(target) = &s.plan.target {
            let original = game.exe_path.as_deref().unwrap_or("the game folder");
            effect(icons::SWITCH_FILE,target,&format!("Use instead of {original}."),"Select",second());
        }
        if !replace && matches!(s.dll_name.as_str(), "bink2w64.dll" | "binkw64.dll") {
            effect(icons::UNDO2, &s.dll_name.replace(".dll", "Hooked.dll"), "Back up the game's own library first.", "Add", success());
        }
        effect(icons::PLUG, &s.dll_name, &format!("MFG Unlocker {tag} in {}", folder.display()), if replace {"Replace"} else {"Add"}, second());
        if s.install_streamline && s.plan.managed(game) {
            effect(icons::FOLDEROPEN, "RTXMFG-Streamline", "Extra NVIDIA runtime.", "Keep", muted());
        } else if s.install_streamline {
            effect(icons::PACKAGE, "RTXMFG-Streamline", &format!("Extra NVIDIA runtime in {}.",folder.display()), "Add", success());
        }
        if replace && super::updates::outdated(game, tag) {effect(icons::UNDO2, current, "Keep this build in case you want to go back.", "Keep", muted());}
    }
    let data = if !same && !remove && !restore {"Existing data stays in the old folder. Nothing is copied to the new one."} else {"Any existing MFG-Unlocker data stays in place."};
    body = body.child(files.child(entry(icons::FOLDEROPEN, "Settings, presets and logs", data, value("Keep", muted()))));
    if !remove && !restore {
        if let Some(message) = s.plan.selected(game).and_then(warning) {
            body = body.child(text(message).font(BODY).color(warn()).wrap().w_full());
        }
        if !s.install_streamline && s.scene_runtime_recommended(game) {
            body = body.child(text("The RTX scene feed needs the separate runtime. Without it this route may not work.").font(BODY).color(warn()).wrap().w_full());
        }
    }
    if restore {
        body = body.child(text("This version will be pinned. Automatic updates will skip this game until you update it manually.").font(BODY).color(muted()).wrap().w_full());
    } else if (remove || !replace) && previous.is_some() {
        body = body.child(text(format!("This ends the rollback to {old}.")).font(BODY).color(warn()));
    }
    if super::drafts::marked(&s.settings,game) {
        body = body.child(text("Unsaved settings stay with their original folder. They will not be applied or discarded.").font(BODY).color(warn()).wrap().w_full());
    }
    let footer = row().w_full().items_center().justify_end().gap(9.0)
        .child(widgets::button("install-dialog-cancel", if s.panel.is_some() {"Back"} else {"Cancel"}, Secondary, false, false).autofocus().h(38.0).on_press(UiState::cancel_install_dialog))
        .child(widgets::button("install-dialog-confirm", label, if remove {Danger} else {Primary}, false, blocked).h(38.0).px(16.0)
            .on_press(move |s: &mut UiState| if remove || restore {s.start_undo()} else {s.start_install()}));
    Desk {title: "Review installation", icon: desk::CHECKLIST, subtitle: game.name.clone(), origin: if remove {"game-undo"} else {"game-install"}, tabs: None, body, footer}.show(s,width,height)
}

pub(super) fn warning(path: &str) -> Option<&'static str> {
    let path = path.to_ascii_lowercase().replace('\\', "/");
    let name = path.rsplit('/').next().unwrap_or_default();
    let has = |parts: &[&str]| parts.iter().any(|part| name.contains(part));
    if has(&["installer", "setup", "prereq"]) {
        Some("This is an installer. It closes before the game starts.")
    } else if has(&["crashreport", "crashpad", "crashhandler", "crashsender", "uploader", "crs-handler", "webhelper", "unins", "redist", "ffmpeg", "qtwebengineprocess", "cpatch"]) {
        Some("This appears to be a support tool. It is unlikely to draw the game. Choose the game executable instead.")
    } else if path.contains("launch") || name == "playrdr2.exe" {
        Some("This looks like a launcher. It may close before the game starts. Choose the program that keeps running while you play.")
    } else if name.starts_with("server") || name.ends_with("server.exe") || name.contains("dedicatedserver") {
        Some("This appears to run a server. Select the game client if you want to change graphics.")
    } else if path.contains("bonuscontent") {
        Some("This appears to open bonus content rather than the main game.")
    } else {
        None
    }
}

pub(super) fn review_launch(s: &mut UiState) {
    let Some(game) = s.selected_game() else { return };
    let target = game.exe_path.as_deref().filter(|p| !p.is_empty() && warning(p).is_none());
    s.panel = Some(if target.is_some() {Panel::Launch} else {Panel::Executable});
    s.launch_error = None;
}

pub(super) fn launch(s: &UiState, width: f32, height: f32) -> El {
    let Some(game) = s.selected_game() else { return el() };
    let path = game.exe_path.as_deref().unwrap_or_default();
    let version = game.install.as_ref().map_or("Not installed", |i| i.version.as_deref().unwrap_or("Unknown version"));
    let mut facts = group(s)
        .child(entry(icons::HARDDRIVE, "Source", "", value(if game.source == "manual" {"Manual"} else {"Steam"}, ink())))
        .child(separator()).child(entry(icons::PLAY, "Target", path, el()))
        .child(separator()).child(entry(icons::WRENCH, "MFG Unlocker", "", value(version, ink())));
    if let Some(f) = s.settings.saved.as_ref().filter(|_| game.install.is_some()) {
        let mode = match f.mode.as_str() {
            "dynamic" if f.dynamic_lock_to_refresh_rate => "Dynamic, display refresh".into(),
            "dynamic" => format!("Dynamic, {} FPS", f.dynamic_custom_target_frame_rate),
            "follow" => "Follow game".into(),
            _ if f.multiplier == 1 => "Off".into(),
            _ => format!("Fixed {}x", f.multiplier),
        };
        let sync = match f.vsync_mode {1 => "Off", 2 => "On", _ => "Game default"};
        facts = facts.child(separator()).child(entry(icons::ACTIVITY, "Requested mode", "", value(mode, ink())))
            .child(separator()).child(entry(desk::MONITOR, "VSync", "", value(sync, ink())));
    }
    let mut body = col().gap(15.0).child(facts);
    let mut footer = row().w_full().items_center().gap(9.0);
    if game.install.is_some() && s.sessions.runs.get(&game.id).is_some_and(|run| run.failure.is_some()) {
        body = body.child(text("Frame generation did not start last time. Review the failure before trying a different profile.").font(BODY).color(warn()).wrap().w_full());
        footer = footer.child(widgets::button("launch-failure", "Last failure", Ghost, false, s.launching)
            .on_press(|s: &mut UiState| {
                s.panel = None;
                dashboard::open_diagnostics(s, diagnostics_state::Page::Overview);
            }));
    }
    if let Some(error) = &s.launch_error {
        body = body.child(desk::result("Launch failed", error, warn()).key("launch-error"));
    }
    body = body.child(text("Unsaved drafts do not affect launch settings.").font(BODY).color(muted()));
    let busy = s.launching || s.install_busy.is_some() || s.auto_update_busy || s.applying_exe || s.settings.saving;
    if let Some(message)=super::updates::activity(s).filter(|_|busy) {
        body=body.child(super::updates::indicator(message));
    }
    let label = if s.launching {"Launching..."} else if s.launch_error.is_some() {"Retry"} else {"Launch game"};
    footer = footer.child(el().grow(1.0))
        .child(widgets::button("launch-cancel", "Cancel", Secondary, false, false).h(38.0).on_press(desk::close))
        .child(widgets::button("launch-confirm", label, Primary, false, busy || path.is_empty() || warning(path).is_some())
            .h(38.0).px(16.0).on_press(UiState::start_launch));
    Desk {title: "Launch game", icon: icons::PLAY, subtitle: game.name.clone(), origin: "game-launch", tabs: None, body, footer}.show(s, width, height)
}
