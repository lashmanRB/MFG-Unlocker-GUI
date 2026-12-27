use std::path::{Path, PathBuf};
use rune::{col, el, row, text, text_input, Align, El, ScrollSpec, TextEdit, Tx};
use rune::tok::TextStyle;
use crate::model::{ExeCandidate, GameEntry, normalize_path};
use super::desk::{self, entry, group, separator, value};
use super::format::format_gigabytes;
use super::management::warning;
use super::picker::Trigger;
use super::state::{Panel, ToastTone, UiState, WorkspaceTab};
use super::theme::{accent, accent_ink, bg, c, danger, dock, hover, ink, line_strong, muted, raised, soft, success, warn, BODY, BODY_12, BODY_MED};
use super::{dashboard, icons, preferences_view, settings_view, widgets};
use widgets::ButtonKind::{Ghost, Primary, Secondary};

#[derive(Default)]
pub(super) struct Plan {
    pub target: Option<String>,
    pub probe: Option<crate::model::CompatReport>,
    candidates: Option<Vec<ExeCandidate>>,
    filter: TextEdit,
    manual: TextEdit,
    entering: bool,
    pub error: Option<String>,
    ticket: u64,
    pub(super) reading: bool,
    scanned: bool,
}

impl Plan {
    fn choices<'a>(&'a self, game: &'a GameEntry) -> &'a [ExeCandidate] {
        self.candidates.as_deref().unwrap_or(&game.exe_candidates)
    }

    pub fn selected<'a>(&'a self, game: &'a GameEntry) -> Option<&'a str> {
        self.target.as_deref().or(game.exe_path.as_deref())
    }

    pub fn folder<'a>(&'a self, game: &'a GameEntry) -> &'a Path {
        self.selected(game).and_then(|path| Path::new(path).parent()).unwrap_or_else(|| Path::new(&game.work_dir))
    }

    pub fn managed(&self, game: &GameEntry) -> bool {
        self.folder(game) == Path::new(&game.work_dir) && game.install.as_ref().is_some_and(|i|i.streamline)
    }

    pub fn clear(&mut self) {
        *self = Self {ticket: self.ticket.wrapping_add(1), ..Self::default()};
    }
}

fn choose(s: &mut UiState, path: &str) {
    if s.install_busy.is_some() || s.applying_exe {return;}
    let Some(game) = s.selected_game() else {return};
    let target = (!game.exe_path.as_deref().is_some_and(|p| normalize_path(p) == normalize_path(path))).then(|| path.to_owned());
    s.plan.error = None;
    if s.plan.target == target {return;}
    s.plan.target = target;
    s.plan.probe = None;
    s.install_error = None;
    if s.plan.target.is_none() {
        s.dll_name = s.selected_game().and_then(|g| g.install.as_ref()).map(|i| i.dll_name.clone()).unwrap_or_default();
    }
    s.default_scene_runtime();
    s.reload_proxies();
}

fn relative_path(input: &str) -> Option<PathBuf> {
    let input = input.trim().replace('/', "\\");
    let input = input.strip_prefix(".\\").unwrap_or(&input);
    if input.len() > 500 || !input.to_ascii_lowercase().ends_with(".exe") || input.contains([':', '*', '?', '"', '<', '>', '|'])
        || input.chars().any(char::is_control) || input.split('\\').any(|p| p.is_empty() || p.ends_with(['.', ' ']) || p.eq_ignore_ascii_case(".exe")) {
        return None;
    }
    Some(input.into())
}

fn enter(s: &mut UiState) {
    let Some(relative) = relative_path(&s.plan.manual.text) else {
        s.plan.error = Some("Use an .exe filename or a relative path inside the game folder. Leave out drive letters and .. segments.".into());
        return;
    };
    let Some(game) = s.selected_game() else {return};
    let path = Path::new(&game.install_dir).join(relative);
    let full = path.display().to_string();
    let choices = s.plan.choices(game);
    if let Some(found) = choices.iter().find(|e| normalize_path(&e.path) == normalize_path(&full)) {
        let saved = found.path.clone();
        choose(s, &saved);
    } else {
        let mut list = choices.to_vec();
        list.push(ExeCandidate {name: path.file_name().unwrap_or_default().to_string_lossy().into_owned(), path: full.clone(), size_bytes: 0});
        s.plan.candidates = Some(list);
        choose(s, &full);
    }
    s.plan.entering = false;
    s.plan.filter.replace_text("");
    s.plan.manual.replace_text("");
}

fn scan(s: &mut UiState) {
    if s.fixture_mode || s.plan.reading {return;}
    let (Some(game), Some(handle)) = (s.selected_game().cloned(), s.handle.clone()) else {return};
    s.plan.ticket = s.plan.ticket.wrapping_add(1);
    let ticket = s.plan.ticket;
    s.plan.error = None;
    s.plan.reading = true;
    let task = rune::task::spawn("Read game programs", move || {
        let result = crate::app_core::scan_programs(&game);
        handle.update_if(move |s: &mut UiState, _: &mut Tx| {
            if s.plan.ticket != ticket || s.selected_id.as_ref() != Some(&game.id) {return false;}
            s.plan.reading = false;
            match result {
                Ok(list) => {
                    let choice = list.iter().find(|e| Some(e.path.as_str()) == s.plan.selected(&game))
                        .or_else(|| list.iter().find(|e| warning(&e.path).is_none())).or_else(|| list.first());
                    if let Some(e) = choice {choose(s, &e.path);}
                    s.plan.candidates = Some(list);
                    s.plan.scanned = true;
                    s.plan.filter.replace_text("");
                }
                Err(error) => s.plan.error = Some(error),
            }
            true
        });
    });
    if let Err(e) = task {s.plan.reading = false; s.plan.error = Some(e.to_string());}
}

fn heading(title: &str) -> El {
    text(title).font(TextStyle::new(18.0, 600.0).tracking(-0.5)).color(ink()).grow(1.0).shrink().truncate()
}

fn note(message: &str, risk: bool) -> El {
    let color = if risk {warn()} else {muted()};
    row().w_full().items_start().gap(9.0).child(icons::glyph(if risk {icons::TRIANGLEALERT} else {icons::INFO}, 15.0, color))
        .child(text(message).font(BODY.lh(18.0)).color(color).wrap().grow(1.0).shrink())
}

fn input(edit: &TextEdit, key: &str, placeholder: &str) -> El {
    text_input(edit, BODY).key(key.to_owned()).label(placeholder).placeholder(placeholder, muted()).align_y(Align::Center)
        .grow(1.0).shrink().min_w(0.0).h(36.0).px(11.0).radius(8.0).fill(bg()).border(1.0, line_strong()).color(ink())
}

fn folder(game: &GameEntry, path: &str) -> String {
    let dir = Path::new(path).parent().unwrap_or(Path::new(&game.install_dir));
    let relative = dir.strip_prefix(&game.install_dir).unwrap_or(dir);
    if relative.as_os_str().is_empty() {"Game folder".into()} else {relative.display().to_string()}
}

fn format_bytes(bytes: u64) -> String {
    let size = bytes as f64 / 1_048_576.0;
    if size < 1.0 {format!("{size:.2} MiB")} else {format!("{size:.1} MiB")}
}

fn program(s: &UiState, game: &GameEntry, exe: &ExeCandidate, compact: bool) -> El {
    let selected = s.plan.selected(game) == Some(&exe.path);
    let current = game.exe_path.as_ref() == Some(&exe.path);
    let path = exe.path.clone();
    let risk = warning(&path);
    let lower = path.to_ascii_lowercase();
    let (kind, color) = if risk.is_some() {
        (if lower.contains("launch") || lower.ends_with("playrdr2.exe") {"Likely launcher"} else if lower.contains("install") || lower.contains("setup") {"Installer"} else if lower.contains("server") {"Server"} else if lower.contains("bonuscontent") {"Bonus content"} else {"Support tool"}, warn())
    } else if exe.size_bytes == 0 {("Manual", muted())}
    else if current || lower.contains("win64-shipping") || lower.contains("\\binaries\\win64\\") || lower.ends_with("_dx12.exe") || lower.ends_with("_dx11.exe") {("Likely game", success())}
    else {("Other program", muted())};
    let mut name = row().w_full().items_center().gap(9.0).child(text(&exe.name).font(TextStyle::new(14.0, 560.0)).color(ink()).shrink().truncate());
    if current {name = name.child(text(if game.install.is_some() {"Installed here"} else {"Current"}).font(BODY_12).color(accent()));}
    let mut detail = folder(game, &path);
    if current {
        if game.compat.bits != 0 {detail.push_str(&format!(" / {}-bit", game.compat.bits));}
        detail.push_str(&format!(" / {}", super::assessment::api(&game.compat)));
    } else {
        detail.push_str(" / Bitness unknown / API unknown");
    }
    let mut item = row().key(format!("exe-{path}")).role("radio").label(exe.name.clone()).checked(selected).focusable(true).press_on_return()
        .w_full().h(69.0).items_center().gap(13.0).px(15.0).radius(11.0).border(1.0, if selected {accent()} else {line_strong()})
        .fill(if selected {c("#212732")} else {raised()}).hover_fill(hover()).help(path.clone())
        .child(el().size(17.0,17.0).radius(8.5).center().border(1.0,if selected {accent()} else {muted()})
            .child(el().size(9.0,9.0).radius(4.5).fill(if selected {accent()} else {bg()})))
        .child(col().grow(1.0).shrink().min_w(0.0).gap(5.0).child(name).child(text(detail).font(BODY_12.mono()).color(soft()).w_full().truncate()));
    if !compact && exe.size_bytes > 0 {item = item.child(value(format_bytes(exe.size_bytes),muted()));}
    item.child(value(kind,color)).disabled(s.plan.reading || s.applying_exe).on_press(move |s: &mut UiState| choose(s, &path))
}

fn programs(s: &UiState, game: &GameEntry, compact: bool) -> El {
    let p = &s.plan;
    let mut page = col().gap(15.0).child(row().w_full().items_center().gap(8.0)
        .child(heading(if compact {"Game executable"} else {"Choose the game executable"}))
        .child(widgets::button_with_icon("enter-path", "Enter path", Ghost, false, p.reading, Some(icons::glyph(icons::PLUS,16.0,soft()))).on_press(|s: &mut UiState| {s.plan.entering = !s.plan.entering; s.plan.error = None;}))
        .child(widgets::button_with_icon("scan-folder", if p.reading {"Scanning..."} else {"Scan folder"}, Secondary, false, p.reading, Some(icons::glyph(icons::FOLDER,16.0,ink()))).h(34.0).px(13.0).on_press(scan)))
        .child(col().w_full().gap(6.0).child(text("Pick the program that stays open while you play. The mod loads from the folder beside it.").font(BODY).color(soft()).wrap().w_full())
            .child(text(&game.install_dir).font(BODY).color(muted()).wrap().w_full()));
    if p.entering {
        page = page.child(col().w_full().gap(6.0).child(text("Path inside the game folder").font(BODY_MED).color(ink()))
            .child(row().w_full().items_center().gap(8.0).child(input(&p.manual, "manual-exe", "bin\\Game.exe").autofocus()
                .on_edit(|s: &mut UiState| &mut s.plan.manual).on_submit(|s: &mut UiState, _| enter(s)))
                .child(widgets::button("manual-select", "Select", Secondary, false, p.reading).on_press(enter))));
    }
    if let Some(error) = p.error.as_ref().or(s.proxy_error.as_ref()) {page = page.child(note(error, true));}
    else if p.scanned {page = page.child(note("Check the selected file before using it.", false));}
    let mut choices: Vec<_> = p.choices(game).iter().collect();
    if choices.len() > 5 {
        page = page.child(row().w_full().gap(7.0).items_center().child(input(&p.filter, "exe-filter", "Filter by filename or folder").on_edit(|s: &mut UiState| &mut s.plan.filter))
            .child(widgets::button("clear-exe-filter", "Clear", Ghost, false, p.filter.text.is_empty()).on_press(|s: &mut UiState| s.plan.filter.replace_text(""))));
        let term = p.filter.text.trim().to_ascii_lowercase().replace('/', "\\");
        choices.retain(|e| e.path.to_ascii_lowercase().contains(&term));
    }
    choices.sort_by_key(|e| game.exe_path.as_ref() != Some(&e.path));
    let mut list = col().key("program-list").gap(8.0).w_full();
    if choices.is_empty() {
        list = list.child(desk::result(if p.filter.text.is_empty() {"No executable found"} else {"No matching programs"}, "Scan the game folder, or enter a path such as bin\\Game.exe.", muted()));
    }
    for exe in choices {list = list.child(program(s,game,exe,compact));}
    page = page.child(list);
    if let Some(risk) = p.selected(game).and_then(warning) {page = page.child(note(risk,true));}
    else if p.target.is_some() && game.install.is_some() {page = page.child(note("Switching requires an uninstall and reinstall. Review both locations before confirming.", true));}
    else if p.choices(game).len() > 1 {page = page.child(note("In Task Manager, right-click the running game and choose Open file location to check the folder.", false));}
    page.child(note("Nothing is uploaded or changed by scanning.", false))
}

fn copy(key: &str, label: &str, contents: String) -> El {
    widgets::button(key, label, Ghost, false, false).on_press(move |s: &mut UiState, tx: &mut Tx| {
        tx.copy(contents.clone());
        s.push_toast(tx, ToastTone::Ok, "Copied");
    })
}

fn inventory(s: &UiState, game: &GameEntry) -> El {
    let target = s.settings.drafts.preset_target();
    let data = if s.settings.game_id.as_ref() == Some(&game.id) && target.work == Path::new(&game.work_dir) && !target.data.as_os_str().is_empty() {
        target.data.display().to_string()
    } else {game.work_dir.clone()};
    let mut report = format!("{}\n{}\n{}\n{data}",game.name,game.install_dir,game.work_dir);
    let mut rows = Vec::new();
    if let Some(path) = &game.exe_path {
        rows.push((icons::PLAY, path.rsplit(['/', '\\']).next().unwrap_or(path).to_owned(), "The executable selected for this game.".to_owned(), "Game"));
    }
    if let Some(i) = &game.install {
        rows.push((icons::WRENCH, i.dll_name.clone(), format!("Loads MFG Unlocker {} when the game starts.", i.version.as_deref().unwrap_or("")), "Mod"));
        if let Some(old) = &i.previous {rows.push((icons::UNDO2,format!("MFG Unlocker {}", old.version.as_deref().unwrap_or("previous build")),"Previous build kept by the app for rollback.".into(),"Backup"));}
        if let Some(name) = &i.bink_backup {rows.push((icons::HARDDRIVE,name.clone(),"Original video library. Restored on uninstall.".into(),"Backup"));}
        if i.streamline {rows.push((icons::FOLDEROPEN,"RTXMFG-Streamline".into(),"Extra NVIDIA runtime added by the app.".into(),"Mod"));}
    }
    if game.compat.has_streamline {rows.push((icons::HARDDRIVE,"NVIDIA Streamline".into(),"The app leaves this runtime alone.".into(),"Game"));}
    if game.compat.has_streamline_folder && !game.install.as_ref().is_some_and(|i|i.streamline) {rows.push((icons::FOLDEROPEN,"RTXMFG-Streamline".into(),"The app leaves this runtime alone.".into(),"Existing"));}
    if s.settings.saved.is_some() && s.settings.game_id.as_ref() == Some(&game.id) {rows.push((icons::FOLDEROPEN,"Settings, presets and session logs".into(),"These stay in place after uninstall.".into(),"Keep"));}
    let mut files = group(s);
    if rows.is_empty() {files = desk::result("No files tracked", "Choose the executable first. Its folder determines where the mod goes.",muted());}
    for (idx,(icon,name,hint,owner)) in rows.into_iter().enumerate() {
        if idx > 0 {files = files.child(separator());}
        report.push_str(&format!("\n{name} / {owner}: {hint}"));
        files = files.child(entry(icon,&name,&hint,value(owner,soft())).py(9.0));
    }
    let mut paths = group(s);
    for (idx,(label,path)) in [("Game folder",&game.install_dir),("Mod folder",&game.work_dir),("Settings and logs",&data)].into_iter().enumerate() {
        if idx > 0 {paths = paths.child(separator());}
        paths = paths.child(entry(icons::FOLDEROPEN,label,path,copy(&format!("path-copy-{idx}"),"Copy",path.clone())));
    }
    let mut page = col().gap(13.0).child(row().w_full().items_center().child(heading(if game.install.is_some() {"Installed files"} else {"Game files"})).child(value(format_gigabytes(game.size_on_disk),muted())))
        .child(row().w_full().items_center().gap(8.0).child(text(&game.work_dir).font(BODY.mono()).color(soft()).grow(1.0).shrink().wrap()).child(copy("files-copy","Copy list",report)))
        .child(files).child(row().w_full().items_center().child(heading("Folder locations"))
            .child(widgets::button("files-open","Open folder",Secondary,false,s.opening).on_press(UiState::start_open_folder))
            .child(widgets::button("files-work","Open mod folder",Ghost,false,s.opening).on_press(UiState::start_open_work_folder))).child(paths);
    if edited(s,game) {page = page.child(note("Showing the saved files. Review your changes to see the proposed installation.",false));}
    page
}

fn edited(s: &UiState, game: &GameEntry) -> bool {
    let proxy = game.install.as_ref().map(|i| &i.dll_name).or_else(|| s.proxy_options.first().map(|p| &p.name));
    let runtime = game.install.as_ref().map_or_else(||s.scene_runtime_recommended(game), |i|i.streamline);
    s.plan.target.is_some() || proxy.is_some_and(|p| p != &s.dll_name) || s.install_streamline != runtime
}

pub(super) fn discard(s: &mut UiState) {
    let switched = s.plan.target.is_some();
    s.sync_selected_exe();
    s.default_scene_runtime();
    s.dll_name = s.selected_game().and_then(|g| g.install.as_ref()).map(|i| i.dll_name.clone())
        .or_else(|| s.proxy_options.first().map(|p| p.name.clone())).unwrap_or_default();
    s.picker = None;
    if switched {s.reload_proxies();}
}

fn settings(s: &mut UiState) {
    discard(s);
    s.panel = None;
    s.tab = WorkspaceTab::Settings;
}

fn options(s: &mut UiState) {s.panel = Some(Panel::Install);}
fn selector(s: &mut UiState) {s.panel = Some(Panel::Executable);}
fn cancel(s: &mut UiState) {discard(s); s.panel = None;}

fn footer(s: &UiState, game: &GameEntry, panel: Panel, compact: bool) -> El {
    let changed = edited(s,game);
    let installed = game.install.is_some();
    let busy = s.applying_exe || s.scanning || s.install_busy.is_some() || s.auto_update_busy || s.plan.reading || s.settings.saving;
    let mut bar = row().w_full().gap(8.0).items_center();
    if let Some(message)=super::updates::activity(s).filter(|_|busy) {
        bar=bar.child(super::updates::indicator(message));
    } else if changed || s.plan.scanned {
        bar = bar.child(widgets::button("discard-install", if compact {"Discard"} else {"Discard changes"}, Ghost, false, busy).on_press(discard));
    } else if installed {
        bar = bar.child(widgets::minor("install-card-undo",if compact {"Uninstall"} else {"Uninstall mod"},icons::TRASH,danger()).disabled(busy).on_press(UiState::request_undo));
    } else {
        bar = bar.child(widgets::button("install-settings", "Game settings", Ghost, false, busy).on_press(settings));
    }
    let tag = s.release.as_ref().map_or("", |r|r.tag.as_str());
    let unavailable = !s.proxy_available() || s.updates.package_error.is_some() || s.release.is_none();
    let mut back: (&str, fn(&mut UiState)) = ("Cancel",cancel);
    let mut primary: (String, fn(&mut UiState), bool) = ("Review install".into(), UiState::request_install, unavailable);
    if s.plan.target.is_some() && !installed && panel == Panel::Executable {
        back = ("Install options", options);
        primary = ("Use executable".into(), UiState::apply_selected_exe, s.proxy_loading || s.proxy_error.is_some());
    } else if s.plan.target.is_some() && installed {
        if panel == Panel::Executable {back = ("Install options", options);}
        primary = ("Review switch".into(), UiState::request_install, unavailable);
    } else if panel == Panel::Executable && s.plan.scanned {
        primary = ("Use scan".into(), |s| {
            if let Some(list) = s.plan.candidates.take() {
                if let Some(mut g) = s.selected_game().cloned() {g.exe_candidates = list; s.replace_game(g);}
            }
            cancel(s);
        }, false);
    } else if panel == Panel::Executable {
        primary = if game.exe_path.is_none() {("Enter path".into(), |s| s.plan.entering = true, false)} else {("Install options".into(),options,false)};
    } else if s.plan.selected(game).is_none() {primary = ("Choose executable".into(), selector, false);}
    else if installed && changed {primary.0 = "Review changes".into();}
    else if installed && super::updates::outdated(game,tag) && !tag.is_empty() {
        back = ("Game settings",settings);
        primary.0 = format!("Update to {tag}");
    } else if installed {
        back = ("Reinstall",UiState::request_install);
        primary = ("Game settings".into(),settings,false);
    }
    let secondary = (back.0 == "Reinstall" && !compact).then(||icons::glyph(icons::REFRESHCW,16.0,ink()));
    let glyph = match primary.0.as_str() {
        "Game settings" => dashboard::TUNE,
        "Use executable" | "Use scan" => icons::CHECK,
        "Choose executable" => icons::SWITCH_FILE,
        "Enter path" => icons::PLUS,
        _ if primary.0.starts_with("Update") => icons::DOWNLOAD,
        _ => icons::NEXT,
    };
    let writing=s.applying_exe || s.install_busy.is_some() || s.settings.saving;
    let back_disabled=writing || (busy && !matches!(back.0,"Cancel"|"Game settings")) || back.0=="Reinstall" && unavailable;
    let primary_disabled=writing || (busy && primary.0!="Game settings") || primary.2;
    bar.child(el().grow(1.0))
        .child(widgets::button_with_icon("install-back",back.0,Secondary,false,back_disabled,secondary).h(38.0).px(14.0).on_press(back.1))
        .child(widgets::button_with_icon(if primary.0 == "Use executable" {"use-exe"} else {"install-card-install"},primary.0,Primary,false,primary_disabled,(!compact).then(||icons::glyph(glyph,16.0,accent_ink()))).h(38.0).px(16.0).on_press(primary.1))
}

fn overview(s: &UiState, g: &GameEntry) -> El {
    let path = s.plan.selected(g).unwrap_or_default();
    let count = s.plan.choices(g).len();
    let caption = if s.plan.target.is_some() {"New selection".into()} else if count > 1 {format!("{count} programs in this game")} else {String::new()};
    let name = if path.is_empty() {"Choose executable"} else {path.rsplit(['/', '\\']).next().unwrap_or(path)};
    let mut title = row().w_full().items_center().gap(10.0).child(text(name).font(BODY_MED).color(ink()).shrink().truncate());
    if let Some(exe) = s.plan.choices(g).iter().find(|e| e.path == path && e.size_bytes > 0) {title = title.child(value(format_bytes(exe.size_bytes),muted()));}
    let mut page = col().gap(14.0).child(row().w_full().items_center().child(heading("Game executable")).child(value(caption,muted())))
        .child(settings_view::action("chosen-target",name).w_full().h(76.0).px(16.0).gap(13.0).items_center().fill(c("#202834")).hover_fill(hover()).border(1.0,c("#465971")).radius(11.0)
            .child(super::view::art_box(s,g,34.0,34.0,11.0).radius(7.0))
            .child(col().grow(1.0).min_w(0.0).shrink().gap(6.0).child(title).child(text(folder(g,path)).font(BODY_12.mono()).color(soft()).truncate().w_full()))
            .child(value(if path.is_empty() {"Choose"} else {"Change"},accent())).child(icons::glyph(icons::RIGHT,14.0,accent())).on_press(selector));
    if let Some(risk) = warning(path) {page = page.child(note(risk,true));}
    let display = if s.proxy_loading {"Reading..."} else if !s.proxy_available() {"Unavailable"} else {&s.dll_name};
    let face=settings_view::action("proxy-trigger","Proxy name").w(195.0).h(36.0).px(11.0).fill(bg());
    let picker=super::picker::choice(face,text(display).font(BODY_MED.mono()).color(ink()).grow(1.0).truncate(),display,super::picker::is_open(s,"proxy-trigger"))
        .disabled(!s.proxy_available() || s.install_busy.is_some()).picker(|s,tx|super::view::proxy_menu(s).show(s,tx));
    let probe = s.plan.probe.as_ref().unwrap_or(&g.compat);
    let managed = s.plan.managed(g);
    let (hint,control) = if s.scene_runtime_recommended(g) || managed {
        let label = match (managed,s.install_streamline) {
            (true,true)=>"Included", (true,false)=>"Remove", (false,true)=>"Recommended", (false,false)=>"Off",
        };
        ("For RTX scene feed in games without their own DLSS integration.",row().items_center().gap(10.0).child(value(label,muted()))
            .child(preferences_view::switch("install-streamline-toggle","Include Streamline runtime",s.install_streamline,s.proxy_loading || s.install_busy.is_some(),|s|s.install_streamline = !s.install_streamline)))
    } else if probe.has_streamline || probe.has_streamline_folder {
        let label = if probe.has_streamline {"Game supplied"} else {"Already present"};
        ("The mod leaves the existing NVIDIA files in place.",row().gap(7.0).items_center().child(icons::glyph(icons::CIRCLECHECK,15.0,success())).child(value(label,soft())))
    } else {
        ("No separate runtime recommended for this target.",widgets::button("install-compat","Check compatibility",Ghost,false,false).on_press(|s: &mut UiState|{discard(s);s.panel = Some(Panel::Compatibility);} ))
    };
    page = page.child(group(s).child(entry(icons::PLUG,"Proxy DLL","The file the game uses to load the mod. Keep the default if unsure.",picker).min_h(71.0))
        .child(separator()).child(entry(icons::PACKAGE,"Streamline runtime",hint,control).min_h(71.0)));
    if let Some(error) = s.proxy_error.as_ref().or(s.install_error.as_ref()).or(s.updates.package_error.as_ref()) {page = page.child(note(error,true));}
    else if !s.proxy_loading && s.proxy_options.is_empty() {page = page.child(note("Every supported proxy name is already used in this folder.",true));}
    if s.dll_name.starts_with("bink") {page = page.child(note(&format!("The game video library will be kept as {} and restored when you uninstall.",s.dll_name.replace(".dll","Hooked.dll")),false));}
    if let Some(report) = s.reports.get(g.app_id) {
        if let Some(first) = report.notes.first() {
            page = page.child(group(s).child(entry(icons::INFO,&format!("Community: {}", super::notes::verdict_label(&report.verdict)),&first.text,value("Reports",soft())))
                .key("install-reports").role("button").focusable(true).press_on_return().on_press(|s: &mut UiState|{discard(s);s.panel = Some(Panel::Community);}));
        }
    }
    if let Some(run) = s.sessions.runs.get(&g.id).filter(|r| g.install.is_some() && (r.failure.is_some() || !r.readings.is_empty() || r.log.is_some())) {
        let (label,hint) = if let Some(f) = &run.failure {(format!("Last session: {}", f.title),"No frames were generated. Reinstalling may not fix this issue.".into())}
        else if let Some(r) = run.readings.last() {("Last session".into(), format!("{:.0} rendered FPS, {:.0} displayed FPS.",r.rendered,r.displayed))}
        else {("Last session".into(),run.log.clone().unwrap_or_default())};
        page = page.child(group(s).key("install-session").role("button").focusable(true).press_on_return()
            .child(entry(if run.failure.is_some() {icons::TRIANGLEALERT} else {icons::ACTIVITY}, &label,&hint,value("View diagnostics",soft())).min_h(67.0))
            .on_press(|s: &mut UiState|{s.panel=None;s.diag.back_to_mod=true;dashboard::open_diagnostics(s,super::diagnostics_state::Page::Overview);}));
    } else {
        let location = Path::new(path).parent().map_or_else(||"Choose a game executable first".into(), |p|p.join(&s.dll_name).display().to_string());
        page = page.child(group(s).key("install-location").role("button").focusable(true).press_on_return()
            .child(entry(icons::FOLDEROPEN,if g.install.is_none() || edited(s,g) {"Install location"} else {"Mod location"},&location,value("Game files",soft())))
            .on_press(|s: &mut UiState|s.panel = Some(Panel::Files)));
    }
    if let Some(old) = g.install.as_ref().and_then(|i|i.previous.as_ref()) {
        page = page.child(row().w_full().gap(10.0).items_center().child(widgets::button("restore-mod",format!("Restore {}",old.version.as_deref().unwrap_or("previous build")),Ghost,false,edited(s,g) || s.install_busy.is_some()).help(old.path.clone())
            .on_press(|s: &mut UiState|{s.install_error=None;s.install_dialog = super::state::InstallDialogMode::Restore;})).child(text("Previous build saved for this installation.").font(BODY_12).color(muted()).shrink().wrap()));
    }
    page
}

pub(super) fn view(s: &UiState, panel: Panel, width: f32, height: f32, titlebar: f32, trailing: f32) -> El {
    let Some(game) = s.selected_game() else {return el()};
    let w = (width - 32.0).min(802.0);
    let mut h = (height * 0.92).round().clamp(340.0, 699.0);
    let clearance = if (width - w) * 0.5 < trailing {titlebar + 1.0} else {0.0};
    h = h.min(height - clearance - 16.0);
    let offset = (clearance - (height - h) * 0.5).max(0.0).ceil();
    let compact = w < 640.0;
    let pad = if compact {20.0} else {24.0};
    let small_title = compact || h < 520.0;
    let title_height = if small_title {28.0} else {35.0};
    let top = 2.0 * pad + 19.0 + 11.0 + title_height + 7.0 + 18.0;
    let installed = game.install.is_some();
    let tag = game.install.as_ref().and_then(|i|i.version.as_deref()).or_else(||s.release.as_ref().map(|r|r.tag.as_str())).unwrap_or("");
    let color = if installed {success()} else {muted()};
    let dot = || el().size(3.0,3.0).radius(1.5).fill(muted());
    let header = col().key("mod-header").w_full().h(top).padding(pad).pr(pad + 45.0)
        .child(dashboard::backdrop(s,game,w,top))
        .child(row().key("mod-caption").w_full().h(19.0).gap(7.0).items_center().child(icons::glyph(icons::WRENCH,17.0,accent()))
            .child(text(if installed {"Manage mod"} else {"Install mod"}).font(TextStyle::new(13.0,550.0)).color(soft())))
        .child(settings_view::action("panel-close","Close").pin(None,Some(pad),Some(pad),None)
            .size(33.0,33.0).center().fill(bg().alpha(0.78)).radius(17.0).child(icons::glyph(icons::X,21.0,ink())).on_press(desk::close))
        .child(el().h(11.0))
        .child(text(&game.name).key("mod-title").font(TextStyle::new(if small_title {22.0} else {28.0},625.0).tracking(-1.0).lh(title_height)).color(ink()).w_full().truncate())
        .child(el().h(7.0))
        .child(row().key("mod-meta").h(18.0).items_center().gap(9.0).child(icons::glyph(if installed {icons::CIRCLECHECK} else {icons::INFO},15.0,color))
            .child(value(if installed {"Installed"} else {"Not installed"},color)).child(dot()).child(value(format!("MFG Unlocker {tag}"),soft())).child(dot())
            .child(value(if game.source == "manual" {"Manual"} else {"Steam"},soft())));
    let tabs = row().w_full().px(pad).h(46.0).gap(if compact {14.0} else {28.0}).items_center()
        .child(desk::tab(Panel::Install,"Installation",icons::PACKAGE,panel == Panel::Install))
        .child(desk::tab(Panel::Executable,"Executable",icons::SWITCH_FILE,panel == Panel::Executable))
        .child(desk::tab(Panel::Files,"Game files",icons::FOLDER,panel == Panel::Files));
    let (origin,body) = match panel {
        Panel::Executable => ("executable",programs(s,game,compact)),
        Panel::Files => ("review-files",inventory(s,game)),
        _ => ("game-install",overview(s,game)),
    };
    let frame = preferences_view::texture(col().key("mod-dialog").w(w).h(h).radius(16.0).clip_rounded(16.0).border(1.0,c("#394150")).fill(dock()),s.prefs.grain,160.0)
        .modal_tx(true,desk::close).on_escape(desk::close).focus_return(origin)
        .child(header).child(tabs).child(separator())
        .child(super::motion::tab(col()).key(format!("mod-scroll-{panel:?}")).grow(1.0).min_h(0.0).w_full().scroll(ScrollSpec{stick_bottom:false})
            .child(col().key("mod-content").w_full().padding(pad).child(body.w_full())))
        .child(separator()).child(footer(s,game,panel,compact).h(67.0).px(pad).fill(raised()));
    super::motion::modal(el().key("mod-shade").pin(Some(0.0),Some(0.0),Some(0.0),Some(0.0)).pt(offset * 2.0).center(),c("#030610").alpha(0.75),frame)
}
