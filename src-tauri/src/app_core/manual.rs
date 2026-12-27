use std::path::{Path,PathBuf};
use crate::{gamedir,nvidia,portable,store};
use crate::model::{GameEntry,StoredGame,normalize_path};
use super::{folder_name,game_id_for,make_entry,record_from_entry,with_state_lock,MAX_EXES};

pub(crate) struct Folder {
    pub root:PathBuf,
    pub name:String,
    pub programs:Vec<String>,
    pub selected:String,
}

pub(crate) fn playable(relative:&str) -> bool {
    let file=relative.rsplit(['/', '\\']).next().unwrap_or_default().to_ascii_lowercase();
    file.ends_with(".exe") && !["launcher","uninstall","crashreport","setup.exe","redist","easyanticheat","battleye"].iter().any(|name|file.contains(name))
}

pub(crate) fn inspect(root:PathBuf) -> Result<Folder,String> {
    if !root.is_dir() {return Err("Choose an existing game folder.".into());}
    let name=folder_name(&root);
    let candidates=gamedir::find_executables(&root,MAX_EXES);
    let relative=|exe:&gamedir::FoundExe|exe.path.strip_prefix(&root).ok().map(|p|p.to_string_lossy().into_owned());
    let programs:Vec<_>=candidates.iter().filter_map(relative).collect();
    let selected=gamedir::pick_default_exe(&candidates,&name,&name).as_ref().and_then(relative)
        .filter(|path|playable(path)).or_else(||programs.iter().find(|p|playable(p)).cloned()).unwrap_or_default();
    Ok(Folder{root,name,programs,selected})
}

fn insert(dir:&Path,root:PathBuf,name:&str,relative:&str) -> Result<GameEntry,String> {
    let name=name.trim();
    if name.is_empty() || name.chars().count()>100 || name.chars().any(char::is_control) {return Err("Enter a game name of up to 100 characters.".into());}
    let mut current=store::load_checked(dir)?;
    let id=game_id_for(&root);
    let canonical=root.canonicalize().map_err(|e|e.to_string())?;
    if current.games.iter().any(|game|game.id==id || Path::new(&game.install_dir).canonicalize().is_ok_and(|path|path==canonical)) {
        return Err("This folder is already in the library. Select the existing game instead.".into());
    }
    let preview=inspect(root)?;
    let selected=preview.programs.iter().find(|item|normalize_path(item)==normalize_path(relative) && playable(item))
        .ok_or("Choose a game executable found in the selected folder.")?;
    let path=preview.root.join(selected);
    if !path.is_file() || !path.canonicalize().is_ok_and(|target|target.starts_with(&canonical)) {
        return Err("The executable must be inside the game folder.".into());
    }
    let choice=StoredGame{exe_path:Some(path.to_string_lossy().into_owned()),..StoredGame::default()};
    let entry=make_entry(name,"manual",None,&preview.root,None,None,Some(&choice),&nvidia::load(dir,false));
    if entry.exe_path!=choice.exe_path {return Err("The selected program changed. Choose the folder again.".into());}
    store::upsert(&mut current,record_from_entry(&entry,None));
    store::save(dir,&current)?;
    Ok(entry)
}

pub(crate) fn add(root:PathBuf,name:String,relative:String) -> Result<GameEntry,String> {
    with_state_lock(||insert(&portable::data_dir()?,root,&name,&relative))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn duplicate_manual_folder_keeps_the_installed_record() -> Result<(),String> {
        let dir=std::env::temp_dir().join(format!("mfg-manual-review-{}",std::process::id()));
        let game=dir.join("Game");
        std::fs::create_dir_all(&game).map_err(|e|e.to_string())?;
        let record=StoredGame{id:game_id_for(&game),install_dir:game.to_string_lossy().into_owned(),dll_name:Some("version.dll".into()),..StoredGame::default()};
        let mut current=store::load(&dir);
        store::upsert(&mut current,record);
        store::save(&dir,&current)?;
        assert!(insert(&dir,game.clone(),"Other name","game.exe").unwrap_err().contains("already"));
        assert_eq!(store::load(&dir).games[0].dll_name.as_deref(),Some("version.dll"));
        assert!(!playable("bin\\Launcher.exe"));
        assert!(playable("bin\\Game-Win64-Shipping.exe"));
        std::fs::remove_file(dir.join("store.json")).map_err(|e|e.to_string())?;
        std::fs::remove_dir(game).map_err(|e|e.to_string())?;
        std::fs::remove_dir(dir).map_err(|e|e.to_string())
    }
}
