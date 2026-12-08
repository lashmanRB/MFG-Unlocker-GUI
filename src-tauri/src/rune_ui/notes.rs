use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::Deserialize;

#[derive(Clone, Debug, Deserialize)]
pub struct NoteEntry {
    pub text: String,
    pub source: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct GameNotes {
    pub name: String,
    pub verdict: String,
    pub notes: Vec<NoteEntry>,
}

#[derive(Debug, Deserialize)]
struct NotesFile {
    updated: String,
    #[serde(rename = "issuesUrl")]
    issues_url: String,
    games: BTreeMap<String, GameNotes>,
}

static NOTES: OnceLock<NotesFile> = OnceLock::new();

fn data() -> &'static NotesFile {
    NOTES.get_or_init(|| {
        serde_json::from_str(include_str!("../../assets/gameNotes.json"))
            .expect("bundled community notes are valid JSON")
    })
}

pub fn notes_for(app_id: Option<u32>) -> Option<&'static GameNotes> {
    let id = app_id?;
    data().games.get(&id.to_string())
}

pub fn updated() -> &'static str {
    &data().updated
}

pub fn issues_url() -> &'static str {
    &data().issues_url
}

pub fn verdict_label(verdict: &str) -> String {
    match verdict {
        "works-with-tweaks" => "needs tweaks".to_string(),
        "mixed" => "mixed reports".to_string(),
        other => other.to_string(),
    }
}
