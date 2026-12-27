use std::collections::{BTreeMap,BTreeSet};
use std::io::Read;
use std::path::Path;
use rune::{FileDialogOptions,TextEdit,Tx};
use serde::Deserialize;
use super::state::{Panel,UiState};
use super::library;

#[derive(Clone,Debug,Deserialize)]
pub(super) struct NoteEntry {
    pub text:String,
    pub source:String,
}

#[derive(Clone,Debug,Deserialize)]
pub(super) struct GameNotes {
    #[serde(default)]
    pub name:String,
    #[serde(default)]
    pub verdict:String,
    pub notes:Vec<NoteEntry>,
}

#[derive(Deserialize)]
struct NotesFile {
    #[serde(default)]
    updated:String,
    #[serde(rename="issuesUrl",default)]
    issues_url:String,
    games:BTreeMap<String,GameNotes>,
}

pub(super) struct Reports {
    pub updated:String,
    pub tracker:String,
    pub games:BTreeMap<u32,GameNotes>,
    pub search:TextEdit,
    pub expanded:BTreeSet<u32>,
    pub error:Option<String>,
    pub loading:bool,
    ticket:u64,
}

impl Default for Reports {
    fn default() -> Self {
        let db:NotesFile=serde_json::from_str(include_str!("../../assets/gameNotes.json")).expect("bundled game reports");
        Self {
            updated:db.updated, tracker:db.issues_url,
            games:db.games.into_iter().filter_map(|(id,info)|id.parse().ok().map(|id|(id,info))).collect(),
            search:TextEdit::default(),expanded:BTreeSet::new(),error:None,loading:false,ticket:0,
        }
    }
}

impl Reports {
    pub(super) fn get(&self,app_id:Option<u32>) -> Option<&GameNotes> {
        self.games.get(&app_id?)
    }

    pub(super) fn matches(&self) -> Vec<(u32,&GameNotes)> {
        let query=library::query(&self.search.text);
        let mut rows:Vec<_>=self.games.iter().filter(|(id,info)| {
            query.is_empty() || id.to_string().contains(&query) || library::query(&info.name).contains(&query)
                || library::query(verdict_label(&info.verdict)).contains(&query)
                || info.notes.iter().any(|note|library::query(&note.text).contains(&query))
        }).map(|(&id,info)|(id,info)).collect();
        rows.sort_by_cached_key(|(_,info)|info.name.to_lowercase());
        rows
    }

    fn merge(&mut self,db:NotesFile) {
        for (id,mut info) in db.games {
            if let Ok(app_id)=id.parse() {
                if info.name.trim().is_empty() {info.name=self.games.get(&app_id).map_or(id,|old|old.name.clone());}
                self.games.insert(app_id,info);
            }
        }
        if !db.updated.is_empty() {self.updated=db.updated;}
        self.expanded.clear();
        self.error=None;
    }
}

pub(super) fn verdict_label(verdict:&str) -> &'static str {
    match verdict {
        "works-with-tweaks"=>"Needs tweaks", "mixed"=>"Mixed reports", "works"=>"Works", "broken"=>"Broken", _=>"Unknown",
    }
}

fn parse(bytes:&[u8]) -> Result<NotesFile,String> {
    let mut db:NotesFile=serde_json::from_slice(bytes.strip_prefix(&[0xef,0xbb,0xbf]).unwrap_or(bytes))
        .map_err(|_|"Choose a valid gameNotes.json database.".to_owned())?;
    db.games.retain(|id,info| {
        id.parse::<u32>().is_ok_and(|n|n>0) && !info.notes.is_empty() && info.notes.iter().all(|note| {
            !note.text.trim().is_empty() && reqwest::Url::parse(&note.source).is_ok_and(|u| {
                u.scheme()=="https" && u.host_str().is_some() && u.username().is_empty() && u.password().is_none()
            })
        })
    });
    if db.games.is_empty() {return Err("No matching reports with HTTPS sources were found.".into());}
    Ok(db)
}

fn read(path:&Path) -> Result<NotesFile,String> {
    const LIMIT:u64=4*1024*1024;
    let mut bytes=Vec::new();
    std::fs::File::open(path).and_then(|f|f.take(LIMIT+1).read_to_end(&mut bytes)).map_err(|e|e.to_string())?;
    if bytes.len() as u64>LIMIT {return Err("Choose a notes database under 4 MiB.".into());}
    parse(&bytes)
}

pub(super) fn choose(s:&mut UiState,tx:&mut Tx) {
    if s.fixture_mode || s.reports.loading {return;}
    s.reports.error=None;
    s.reports.ticket=s.reports.ticket.wrapping_add(1);
    let ticket=s.reports.ticket;
    let options=FileDialogOptions{title:"Load notes database".into(),add_to_recent:false,..FileDialogOptions::default()}.filter("Game notes",&["json"]);
    tx.open_files(options,move |s:&mut UiState,result,_| {
        if s.reports.ticket!=ticket || s.panel!=Some(Panel::Community) {return;}
        let paths=match result {
            Ok(Some(paths))=>paths,Ok(None)=>return,Err(e)=>{s.reports.error=Some(e.to_string());return;}
        };
        let [path]=paths.as_slice() else {s.reports.error=Some("Select one gameNotes.json file.".into());return};
        let path=path.clone();
        let Some(handle)=s.handle.clone() else {return};
        s.reports.loading=true;
        let task=rune::task::spawn("Read community notes",move || {
            let result=read(&path);
            handle.update_if(move |s:&mut UiState,_:&mut Tx| {
                if s.reports.ticket!=ticket {return false;}
                s.reports.loading=false;
                match result {Ok(db)=>s.reports.merge(db),Err(error)=>s.reports.error=Some(error)}
                true
            });
        });
        if let Err(e)=task {s.reports.loading=false;s.reports.error=Some(e.to_string());}
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn local_notes_merge_only_valid_games_and_keep_the_tracker() -> Result<(),String> {
        let mut reports=Reports::default();
        let count=reports.games.len();
        let tracker=reports.tracker.clone();
        reports.merge(parse(br#"{"updated":"2026-12-10","issuesUrl":"file:///ignore","games":{
            "9999911":{"name":"Test game","verdict":"mixed","notes":[{"text":"Alternate hook","source":"https://example.org/a"}]},
            "9999912":{"notes":[{"text":"Ignored","source":"file:///bad"}]}}}"#)?);
        assert_eq!(reports.games.len(),count+1);
        assert_eq!(reports.tracker,tracker);
        assert!(reports.get(Some(9999912)).is_none());
        for search in ["9999911","alternate-hook","mixed reports","TestGame"] {
            reports.search.replace_text(search);
            assert!(reports.matches().iter().any(|(id,_)|*id==9999911));
        }
        assert!(parse(br#"{"games":{}}"#).is_err());
        Ok(())
    }
}
