use std::collections::HashSet;
use std::fs;
use std::io::Read;
use std::path::{Path,PathBuf};
use super::{parse_manifest,path_key,SteamApp,REDIST_APP_ID};

#[derive(Clone,Debug)]
pub(crate) struct Review {
    pub root:PathBuf,
    pub apps:Vec<SteamApp>,
    pub skipped:usize,
}

fn app(file:&fs::DirEntry,common:&Path) -> Option<SteamApp> {
    const LIMIT:u64=2_000_000;
    if !file.file_type().ok()?.is_file() {return None;}
    let mut text=String::new();
    fs::File::open(file.path()).ok()?.take(LIMIT+1).read_to_string(&mut text).ok()?;
    if text.len() as u64>LIMIT {return None;}
    let m=parse_manifest(&text)?;
    let filename=format!("appmanifest_{}.acf",m.app_id);
    if m.app_id==0 || m.app_id==REDIST_APP_ID || m.state_flags&4==0 || !file.file_name().to_str()?.eq_ignore_ascii_case(&filename) {return None;}
    let name=&m.install_dir;
    if name.ends_with('.') || name.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|']) || name.chars().any(char::is_control) {return None;}
    let install_dir=common.join(name);
    if !install_dir.is_dir() {return None;}
    Some(SteamApp{app_id:m.app_id,name:m.name,install_dir,size_on_disk:m.size_on_disk})
}

pub(super) fn scan(root:&Path) -> Result<Review,String> {
    let steamapps=root.join("steamapps");
    let common=steamapps.join("common");
    let files=fs::read_dir(&steamapps).map_err(|e|format!("Cannot open {}: {e}",steamapps.display()))?;
    let mut review=Review{root:root.to_path_buf(),apps:Vec::new(),skipped:0};
    let mut folders=HashSet::new();
    for file in files {
        let file=file.map_err(|e|format!("Cannot read {}: {e}",steamapps.display()))?;
        let name=file.file_name().to_string_lossy().to_ascii_lowercase();
        if !name.starts_with("appmanifest_") || !name.ends_with(".acf") {continue;}
        match app(&file,&common) {
            Some(found) if folders.insert(path_key(&found.install_dir))=>review.apps.push(found),
            _=>review.skipped+=1,
        }
    }
    review.apps.sort_by_cached_key(|a|a.name.to_lowercase());
    Ok(review)
}

pub(crate) fn review(selected:&Path) -> Result<Review,String> {
    let root=if selected.file_name().is_some_and(|s|s.eq_ignore_ascii_case("steamapps")) {
        selected.parent().ok_or("Choose steamapps or its parent library.")?
    } else {selected};
    let result=scan(root)?;
    if result.apps.is_empty() {return Err("No installed games found. Check the selected steamapps folder and its common directory.".into());}
    Ok(result)
}

pub(crate) fn collect(libraries:&[PathBuf],warnings:&mut Vec<String>) -> Result<Vec<SteamApp>,String> {
    let mut apps=Vec::new();
    let mut seen=HashSet::new();
    let mut readable=0;
    for root in libraries {
        match scan(root) {
            Ok(source)=>{
                readable+=1;
                apps.extend(source.apps.into_iter().filter(|a|seen.insert(path_key(&a.install_dir))));
            }
            Err(error)=>warnings.push(error),
        }
    }
    if !libraries.is_empty() && readable==0 {
        return Err(warnings.join("\n"));
    }
    Ok(apps)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn review_rejects_mismatched_paths_and_unfinished_titles() -> Result<(),String> {
        let root=std::env::temp_dir().join(format!("mfg-manifests-{}",std::process::id()));
        fs::create_dir(&root).map_err(|e|e.to_string())?;
        let dir=root.join("steamapps");
        let folder=dir.join("common").join("Example");
        fs::create_dir_all(&folder).map_err(|e|e.to_string())?;
        let cases=[(1,1,"Example",4),(2,3,"Example",4),(4,4,"..",4),(5,5,"Example",2),(6,6,"Missing",4),(7,7,".",4),(8,8,"Example/../Example",4)];
        for (file,id,name,flags) in cases {
            let data=format!(r#""AppState" {{ "appid" "{id}" "name" "Example" "installdir" "{name}" "StateFlags" "{flags}" "SizeOnDisk" "1024" }}"#);
            fs::write(dir.join(format!("appmanifest_{file}.acf")),data).map_err(|e|e.to_string())?;
        }
        let found=review(&dir)?;
        assert_eq!(found.root,root);
        assert_eq!(found.apps.len(),1);
        assert_eq!(found.apps[0].app_id,1);
        assert_eq!(found.skipped,cases.len()-1);
        let missing=root.join("missing");
        let mut errors=Vec::new();
        assert_eq!(collect(&[root.clone(),root.clone(),missing.clone()],&mut errors)?.len(),1);
        assert_eq!(errors.len(),1);
        assert!(collect(&[missing],&mut Vec::new()).is_err());
        for (file,..) in cases {fs::remove_file(dir.join(format!("appmanifest_{file}.acf"))).map_err(|e|e.to_string())?;}
        assert!(review(&root).is_err());
        for path in [folder,dir.join("common"),dir,root] {fs::remove_dir(path).map_err(|e|e.to_string())?;}
        Ok(())
    }
}
