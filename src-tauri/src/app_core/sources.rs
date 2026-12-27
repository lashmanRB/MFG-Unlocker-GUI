use std::collections::HashSet;
use std::path::{Path,PathBuf};
use crate::model::{GameEntry,Store,normalize_path};
use crate::{steam,store,nvidia,portable};
use super::{make_entry,record_from_entry,with_state_lock,run_parallel,WORKERS};

pub(crate) fn merge(review:steam::source::Review) -> Result<Vec<GameEntry>,String> {
    with_state_lock(||merge_at(&portable::data_dir()?,review))
}

fn merge_at(dir:&Path,review:steam::source::Review) -> Result<Vec<GameEntry>,String> {
    let mut current=store::load_checked(dir)?;
    let checked=steam::source::review(&review.root)?;
    if checked.apps!=review.apps {return Err("The Steam library changed. Review it again before merging.".into());}
    let previous:std::collections::HashMap<_,_>=current.games.iter().map(|g|(normalize_path(&g.install_dir),g)).collect();
    let index=nvidia::load(dir,false);
    let library=checked.root.to_string_lossy().into_owned();
    let games=run_parallel(&checked.apps,WORKERS,|app| {
        let record=previous.get(&normalize_path(&app.install_dir.to_string_lossy())).copied();
        make_entry(&app.name,"steam",Some(app.app_id),&app.install_dir,Some(app.size_on_disk),Some(library.clone()),record,&index)
    });
    if games.len()!=checked.apps.len() {return Err("Some game folders could not be inspected. No entries were merged.".into());}
    for game in &games {
        let prior=current.games.iter().find(|r|r.id==game.id);
        let record=record_from_entry(game,prior);
        store::upsert(&mut current,record);
    }
    if !current.extra_libraries.iter().any(|p|normalize_path(p)==normalize_path(&library)) {current.extra_libraries.push(library);}
    store::save(dir,&current)?;
    Ok(games)
}

pub(super) fn include_extra(libraries:&mut Vec<PathBuf>,current:&Store) {
    let mut seen:HashSet<_>=libraries.iter().map(|root|normalize_path(&root.to_string_lossy())).collect();
    for path in &current.extra_libraries {
        if seen.insert(normalize_path(path)) {libraries.push(PathBuf::from(path));}
    }
}

pub(super) fn retain_records(next:&mut Store,previous:&Store) {
    let seen:HashSet<_>=next.games.iter().map(|g|g.id.clone()).collect();
    for record in &previous.games {
        if !seen.contains(&record.id) && (record.dll_name.is_some() || record.source=="manual") {
            next.games.push(record.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::StoredGame;
    use std::fs;

    #[test]
    fn merging_a_manual_game_preserves_its_install_and_rechecks_the_preview() -> Result<(),String> {
        let dir=std::env::temp_dir().join(format!("mfg-source-{}",std::process::id()));
        fs::create_dir(&dir).map_err(|e|e.to_string())?;
        let steamapps=dir.join("steamapps");
        let folder=steamapps.join("common").join("Example");
        fs::create_dir_all(&folder).map_err(|e|e.to_string())?;
        let manifest=steamapps.join("appmanifest_91.acf");
        let raw=r#""AppState" { "appid" "91" "name" "Example" "installdir" "Example" "StateFlags" "4" }"#;
        fs::write(&manifest,raw).map_err(|e|e.to_string())?;
        let game=StoredGame{id:super::super::game_id_for(&folder),source:"manual".into(),install_dir:folder.to_string_lossy().into_owned(),
            dll_name:Some("version.dll".into()),installed_work_dir:Some("old-target".into()),..StoredGame::default()};
        store::save(&dir,&Store{games:vec![game],..Store::default()})?;
        let preview=steam::source::review(&dir)?;
        assert_eq!(merge_at(&dir,preview.clone())?.len(),1);
        assert_eq!(merge_at(&dir,preview.clone())?.len(),1);
        let stored=store::load_checked(&dir)?;
        assert_eq!(stored.games.len(),1);
        assert_eq!(stored.extra_libraries.len(),1);
        assert_eq!(stored.games[0].installed_work_dir.as_deref(),Some("old-target"));
        assert_eq!(stored.games[0].dll_name.as_deref(),Some("version.dll"));
        let mut next=Store::default();
        retain_records(&mut next,&stored);
        assert_eq!(next.games.len(),1);
        fs::write(&manifest,raw.replace("\"name\" \"Example\"","\"name\" \"Changed\"")).map_err(|e|e.to_string())?;
        assert!(merge_at(&dir,preview).is_err());
        assert_eq!(store::load_checked(&dir)?.games[0].name,"Example");
        for path in [manifest,dir.join("store.json")] {fs::remove_file(path).map_err(|e|e.to_string())?;}
        for path in [folder,steamapps.join("common"),steamapps,dir] {fs::remove_dir(path).map_err(|e|e.to_string())?;}
        Ok(())
    }
}
