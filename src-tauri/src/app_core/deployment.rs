use std::fs;
use std::path::Path;
use crate::model::{CompatReport, GameEntry, ProxyOption, ReleaseInfo, STREAMLINE_DIR};
use crate::{compat, gamedir, install, portable, release, store};
use super::{available_proxies, bink_backup_of, find_record, with_state_lock, work_dir_in, PROXY_NAMES};

fn destination<'a>(game: &GameEntry, exe: &'a Path) -> Result<&'a Path, String> {
    let root = Path::new(&game.install_dir);
    let absolute = root.canonicalize().map_err(|e| format!("Cannot open {}: {e}", root.display()))?;
    if !exe.is_file() || !exe.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
        || exe.components().any(|part| matches!(part,std::path::Component::ParentDir))
        || !exe.starts_with(root) || exe.is_symlink() || !exe.canonicalize().is_ok_and(|p| p.starts_with(&absolute)) {
        return Err("Choose an existing executable inside the game folder.".into());
    }
    let work = exe.parent().ok_or("The program has no parent folder.")?;
    if game.install.is_some() {
        let old = Path::new(&game.work_dir).canonicalize().map_err(|e| format!("Cannot open the installed folder: {e}"))?;
        if !old.starts_with(&absolute) {return Err("The tracked proxy is outside the game folder. Nothing was changed.".into());}
    }
    Ok(work)
}

fn options(game: &GameEntry, work: &Path) -> Result<Vec<ProxyOption>, String> {
    let same = work == Path::new(&game.work_dir);
    let tracked = game.install.as_ref().filter(|_| same).map(|i| i.dll_name.as_str());
    for &name in PROXY_NAMES {
        if Some(name) != tracked && work.join(name).is_file() && install::is_mod_image(&work.join(name)) {
            return Err(format!("A separate mod copy was found at {}. It will not be overwritten.",work.join(name).display()));
        }
    }
    Ok(available_proxies(work, tracked))
}

pub(crate) fn inspect(game: &GameEntry, exe: &str) -> Result<(Vec<ProxyOption>,CompatReport), String> {
    let path = Path::new(exe);
    let work = destination(game,path)?;
    let report = compat::classify_with_target(Path::new(&game.install_dir),Some(work),&gamedir::probe_target(Some(path)));
    Ok((options(game,work)?,report))
}

pub(crate) fn apply(game: &GameEntry, exe: &str, dll: &str, runtime: bool, reviewed: &ReleaseInfo, progress: impl Fn(usize)) -> Result<GameEntry,String> {
    super::with_package_lock(|| {
        let dir = portable::data_dir()?;
        let package = checked_package(&dir,reviewed)?;
        with_state_lock(||deploy(&dir,game,exe,dll,runtime,&package,progress))
    })
}

pub(super) fn checked_package(dir: &Path, reviewed: &ReleaseInfo) -> Result<release::CachedRelease,String> {
    let latest = release::latest_info(dir,false)?;
    if reviewed.tag != latest.tag || reviewed.sha256 != latest.sha256 || reviewed.download_url != latest.download_url {
        return Err("The mod release changed. Review the installation again.".into());
    }
    release::package(dir,&latest,false)
}

pub(super) fn apply_at(dir: &Path, game: &GameEntry, exe: &str, dll: &str, runtime: bool, package: &release::CachedRelease) -> Result<GameEntry,String> {
    deploy(dir,game,exe,dll,runtime,package,|_| {})
}

fn deploy(dir: &Path, game: &GameEntry, exe: &str, dll: &str, runtime: bool, package: &release::CachedRelease, progress: impl Fn(usize)) -> Result<GameEntry,String> {
    progress(1);
    let mut store = store::load_checked(dir)?;
    let mut record = find_record(&store,&game.id)?;
    let old = Path::new(&game.work_dir);
    if record.install_dir != game.install_dir || record.exe_path != game.exe_path || record.install_info() != game.install || work_dir_in(dir,&game.id)? != old {
        return Err("The installation changed. Rescan and review both locations again.".into());
    }
    let work = destination(game,Path::new(exe))?;
    let prior = game.install.as_ref();
    let same = old == work;
    let replace = same && prior.is_some_and(|i| i.dll_name == dll);
    let managed = prior.is_some_and(|i| i.streamline);
    let keep_runtime = managed && same && runtime;
    if let Some(i) = prior {install::verify_proxy(old,i)?;}
    if !options(game,work)?.iter().any(|option| option.name == dll) {
        return Err("The proxy is not available in the selected folder. Review the proxy name again.".into());
    }
    if runtime && !keep_runtime && (work.join(STREAMLINE_DIR).symlink_metadata().is_ok() || work.join("sl.interposer.dll").exists()) {
        return Err("The target already has a Streamline runtime. Its files were left alone.".into());
    }
    if managed {
        let folder = old.join(STREAMLINE_DIR);
        let library = folder.join("sl.interposer.dll");
        if !library.is_file() || library.is_symlink() || folder.is_symlink() || folder.canonicalize().ok().and_then(|p|p.parent().map(Path::to_owned)) != old.canonicalize().ok() {
            return Err("The managed runtime is missing or points elsewhere. Check the original installation.".into());
        }
    }
    progress(2);
    let info = install::staged(work, |stage,moves| {
        let mut info = install::install_package(dir,stage,dll,runtime && !keep_runtime,Some(package))?;
        progress(3);
        info.streamline = runtime;
        info.bink_backup = bink_backup_of(dll);
        if let Some(i) = prior {
            let proxy = old.join(&i.dll_name);
            install::verify_proxy(old,i)?;
            if replace {
                info.previous = install::stash_previous(dir,old,&proxy,dll,package)?;
                if let Some(previous) = &mut info.previous {previous.version = i.version.clone();}
                else {info.previous = i.previous.clone();}
            }
            moves.place(proxy.clone(),stage.join("previous.proxy"))?;
            if !replace {
                if let Some(name) = &i.bink_backup {moves.place(old.join(name),proxy)?;}
            }
            if managed && !keep_runtime {
                moves.take_runtime(old,stage)?;
            }
        }
        let target = work.join(dll);
        if !replace {
            if let Some(name) = &info.bink_backup {moves.place(target.clone(),work.join(name))?;}
        }
        if runtime && !keep_runtime {moves.place(stage.join(STREAMLINE_DIR),work.join(STREAMLINE_DIR))?;}
        moves.place(stage.join(dll),target)?;
        progress(4);
        install::verify_proxy(work,&info)?;
        record.exe_path = Some(exe.into());
        record.installed_work_dir = Some(work.display().to_string());
        record.dll_name = Some(info.dll_name.clone());
        record.sha256 = Some(info.sha256.clone());
        record.installed_at = Some(info.installed_at);
        record.version = info.version.clone();
        record.bink_backup = info.bink_backup.clone();
        record.previous = info.previous.clone();
        record.streamline = runtime;
        store::upsert(&mut store,record);
        store::save(dir,&store)?;
        Ok::<_,String>(info)
    })?;
    if managed && !keep_runtime {let _ = fs::remove_dir(old.join(STREAMLINE_DIR));}
    let mut entry = game.clone();
    entry.install = Some(info);
    entry.exe_path = Some(exe.into());
    entry.work_dir = work.display().to_string();
    if !entry.exe_candidates.iter().any(|item| item.path == exe) {
        let path = Path::new(exe);
        entry.exe_candidates.insert(0,crate::model::ExeCandidate {
            path: exe.into(), name: path.file_name().unwrap_or_default().to_string_lossy().into_owned(),
            size_bytes: path.metadata().map_or(0, |m| m.len()),
        });
    }
    let mut report = compat::classify_with_target(Path::new(&entry.install_dir),Some(work),&gamedir::probe_target(Some(Path::new(exe))));
    report.nvidia_tier = game.compat.nvidia_tier;
    report.nvidia_name.clone_from(&game.compat.nvidia_name);
    if report.nvidia_tier > 0 && matches!(report.state.as_str(),"unknown"|"no-frame-gen") {report.state = "likely".into();}
    entry.compat = report;
    Ok(entry)
}
