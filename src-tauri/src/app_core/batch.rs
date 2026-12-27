use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use crate::model::{GameEntry, InstallInfo, ReleaseInfo, StoredGame, STREAMLINE_DIR};
use crate::{install, portable, release, store};
use super::{bink_backup_of, deployment, find_record, remove_entry_at, with_state_lock, work_dir_in, PROXY_NAMES};

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct Change {
    path: PathBuf,
    saved: Option<(PathBuf,String)>,
    expected: Option<String>,
}

pub(crate) struct Undo {
    before: StoredGame,
    after: Option<InstallInfo>,
    work: PathBuf,
    files: Vec<Change>,
    scratch: Scratch,
}

fn fingerprint(path: &Path) -> Result<Option<String>,String> {
    match path.symlink_metadata() {
        Ok(meta) if meta.is_file() => release::sha256_file(path).map(Some),
        Ok(_) => Err(format!("{} is not a regular file.",path.display())),
        Err(e) if e.kind()==std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("Cannot check {}: {e}",path.display())),
    }
}

fn copy_checked(from: &Path, to: &Path, hash: &str) -> Result<(),String> {
    fs::copy(from,to).map_err(|e|format!("Cannot save {}: {e}",from.display()))?;
    if release::sha256_file(to)? != hash {return Err(format!("The copy of {} failed verification.",from.display()));}
    Ok(())
}

fn check_runtime(work: &Path) -> Result<(),String> {
    let folder = work.join(STREAMLINE_DIR);
    if folder.symlink_metadata().is_ok() {
        let root = work.canonicalize().map_err(|e|e.to_string())?;
        if !folder.is_dir() || folder.is_symlink() || folder.canonicalize().ok().as_deref()!=Some(root.join(STREAMLINE_DIR).as_path()) {
            return Err("The runtime folder has changed. Check its location.".into());
        }
    }
    Ok(())
}

impl Undo {
    fn remember(&mut self, relative: &Path, expected: Option<String>) -> Result<(),String> {
        let path = self.work.join(relative);
        let current = fingerprint(&path)?;
        if current == expected {return Ok(());}
        let saved = if let Some(hash) = current {
            let dest = self.scratch.0.join(self.files.len().to_string());
            copy_checked(&path,&dest,&hash)?;
            Some((dest,hash))
        } else {None};
        self.files.push(Change {path,saved,expected});
        Ok(())
    }

    pub(crate) fn revert(&self) -> Result<(),String> {
        with_state_lock(||self.revert_at(&portable::data_dir()?))
    }

    pub(super) fn revert_at(&self, dir: &Path) -> Result<(),String> {
        let mut current = store::load_checked(dir)?;
        let record = find_record(&current,&self.before.id)?;
        if record.install_info()!=self.after || record.exe_path!=self.before.exe_path || record.install_dir!=self.before.install_dir
            || work_dir_in(dir,&record.id)?.canonicalize().ok().as_ref()!=Some(&self.work) {
            return Err("This installation changed after the batch. Nothing was overwritten.".into());
        }
        if let Some(info)=&self.after {install::verify_proxy(&self.work,info)?;}
        if self.before.streamline || self.after.as_ref().is_some_and(|i|i.streamline) {check_runtime(&self.work)?;}
        for change in &self.files {
            if fingerprint(&change.path)? != change.expected {
                return Err(format!("{} changed after the batch. Nothing was overwritten.",change.path.display()));
            }
        }
        // Restoring an older build consumes its backup. Recreate it before moving the proxy.
        if let Some(previous)=&self.before.previous {
            let path=Path::new(&previous.path);
            let backups=dir.join("backups").canonicalize().map_err(|e|e.to_string())?;
            if !path.parent().and_then(|p|p.canonicalize().ok()).is_some_and(|p|p.starts_with(&backups)) {
                return Err("The original backup location changed.".into());
            }
            if fingerprint(path)?.is_none() {
                let info=self.after.as_ref().filter(|i|i.sha256==previous.sha256).ok_or("The previous backup is missing.")?;
                let mut source=fs::File::open(self.work.join(&info.dll_name)).map_err(|e|e.to_string())?;
                let mut file=fs::File::create_new(path).map_err(|e|e.to_string())?;
                let copied=std::io::copy(&mut source,&mut file);
                drop(file);
                if copied.is_err() || fingerprint(path).ok().flatten().as_ref()!=Some(&previous.sha256) {
                    let _=fs::remove_file(path);
                    return Err("Could not recreate the previous backup.".into());
                }
            } else if fingerprint(path)?.as_ref()!=Some(&previous.sha256) {return Err("The previous backup changed.".into());}
        }
        let runtime=self.work.join(STREAMLINE_DIR);
        let create_runtime=self.before.streamline && !runtime.exists();
        let remove_runtime=!self.before.streamline && self.after.as_ref().is_some_and(|i|i.streamline);
        if create_runtime {fs::create_dir(&runtime).map_err(|e|e.to_string())?;}
        let result=install::staged(&self.work,|stage,moves| {
            for (index,change) in self.files.iter().enumerate() {
                if let Some((saved,hash))=&change.saved {copy_checked(saved,&stage.join(index.to_string()),hash)?;}
            }
            for (index,change) in self.files.iter().enumerate() {
                if change.expected.is_some() {
                    let held=stage.join(format!("held-{index}"));
                    moves.place(change.path.clone(),held.clone())?;
                    if fingerprint(&held)?!=change.expected {return Err("A file changed during undo.".into());}
                }
                if change.saved.is_some() {moves.place(stage.join(index.to_string()),change.path.clone())?;}
            }
            if let Some(info)=self.before.install_info() {install::verify_proxy(&self.work,&info)?;}
            let mut original=self.before.clone();
            original.name=record.name;
            original.size_on_disk=record.size_on_disk;
            original.library_path=record.library_path;
            store::upsert(&mut current,original);
            store::save(dir,&current)
        });
        if (result.is_err() && create_runtime) || (result.is_ok() && remove_runtime) {let _=fs::remove_dir(runtime);}
        result
    }
}

pub(crate) fn run(game: &GameEntry, install: Option<(&str,bool,&ReleaseInfo)>) -> Result<(GameEntry,Undo),String> {
    let dir=portable::data_dir()?;
    match install {
        Some((dll,runtime,reviewed)) => super::with_package_lock(|| {
            let package=deployment::checked_package(&dir,reviewed)?;
            with_state_lock(||run_at(&dir,game,Some((dll,runtime,&package))))
        }),
        None => with_state_lock(||run_at(&dir,game,None)),
    }
}

pub(super) fn run_at(dir: &Path, game: &GameEntry, install: Option<(&str,bool,&release::CachedRelease)>) -> Result<(GameEntry,Undo),String> {
    static SERIAL: AtomicU64 = AtomicU64::new(0);
    let before=find_record(&store::load_checked(dir)?,&game.id)?;
    let work=Path::new(&game.work_dir).canonicalize().map_err(|e|e.to_string())?;
    if before.install_info()!=game.install || before.exe_path!=game.exe_path || before.install_dir!=game.install_dir
        || !work.starts_with(Path::new(&game.install_dir).canonicalize().map_err(|e|e.to_string())?)
        || work_dir_in(dir,&game.id)?!=Path::new(&game.work_dir) {return Err("The installation changed. Review the game again.".into());}
    let original=game.install.as_ref();
    if let Some(info)=original {install::verify_proxy(&work,info)?;}
    let dll=install.map(|i|i.0).or(before.dll_name.as_deref()).ok_or("No proxy selected.")?;
    if !PROXY_NAMES.contains(&dll) || original.is_some_and(|i|i.dll_name!=dll) {return Err("The proxy name changed.".into());}
    let folder=dir.join(format!("batch-{}-{}-{}",std::process::id(),release::unix_now(),SERIAL.fetch_add(1,Ordering::Relaxed)));
    fs::create_dir(&folder).map_err(|e|format!("Cannot prepare batch undo: {e}"))?;
    let mut undo=Undo {before:before.clone(),after:None,work,files:Vec::new(),scratch:Scratch(folder)};
    let mut proxy_after=install.map(|i|i.2.sha256.clone()).or_else(||before.previous.as_ref().map(|p|p.sha256.clone()));
    if let Some(name)=bink_backup_of(dll) {
        if original.is_none() {
            let hash=fingerprint(&undo.work.join(dll))?.ok_or("Original video library missing.")?;
            undo.remember(Path::new(&name),Some(hash))?;
        } else if proxy_after.is_none() {
            proxy_after=fingerprint(&undo.work.join(&name))?;
            undo.remember(Path::new(&name),None)?;
        }
    }
    undo.remember(Path::new(dll),proxy_after)?;
    let runtime=install.is_some_and(|i|i.1);
    if before.streamline!=runtime {
        check_runtime(&undo.work)?;
        if before.streamline && fingerprint(&undo.work.join(STREAMLINE_DIR).join("sl.interposer.dll"))?.is_none() {
            return Err("The managed runtime is missing. Rescan the game before changing it.".into());
        }
        let source=install.and_then(|i|i.2.streamline_dir.as_ref());
        for name in ["sl.interposer.dll","LICENSE-Streamline.txt","Streamline-3rd-party-licenses.md"] {
            let expected=match source {Some(folder)=>fingerprint(&folder.join(name))?,None=>None};
            undo.remember(&Path::new(STREAMLINE_DIR).join(name),expected)?;
        }
    }
    let updated=match install {
        Some((_,runtime,package))=>{
            let exe=game.exe_path.as_deref().ok_or("Choose the game executable first.")?;
            if Path::new(exe).parent()!=Some(Path::new(&game.work_dir)) {return Err("Review the installed folder before continuing.".into());}
            deployment::apply_at(dir,game,exe,dll,runtime,package)?
        }
        None=>remove_entry_at(dir,game,before.previous.is_some())?,
    };
    undo.after.clone_from(&updated.install);
    Ok((updated,undo))
}
