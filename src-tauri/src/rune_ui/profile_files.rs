use rune::{col, row, text, text_input, El, FileDialogOptions, TextEdit, Tx};
use crate::model::{GameSettings, CONTROL_FILE, UI_INI};
use crate::settings::{advanced::HAIR_INI, import};
use super::state::{Panel, UiState};
use super::fields;
use super::theme::{ink, muted, warn, BODY, BODY_MED, MONO};
use super::widgets::{button, ButtonKind};

#[derive(Default)]
pub(super) struct Import {
    search:TextEdit,
    ticket: u64,
    busy: bool,
    result: Option<Result<(GameSettings,usize),String>>,
}

impl Import {
    pub(super) fn cancel(&mut self) {
        self.search.replace_text("");
        self.ticket = self.ticket.wrapping_add(1);
        self.busy = false;
        self.result = None;
    }
}

fn choose(state:&mut UiState, tx:&mut Tx) {
    state.settings.import.cancel();
    let ticket=state.settings.import.ticket;
    let options=FileDialogOptions {
        title:"Read settings files".into(), add_to_recent:false, ..FileDialogOptions::default()
    }.filter("Settings files", &["json","ini"]);
    tx.open_files(options,move |s:&mut UiState,answer,_| {
        if s.settings.import.ticket!=ticket || s.panel!=Some(Panel::SettingsFiles) {return;}
        let paths=match answer {
            Ok(Some(paths))=>paths,
            Ok(None)=>return,
            Err(e)=>{s.settings.import.result=Some(Err(e.to_string()));return;}
        };
        let Some(handle)=s.handle.clone() else {return};
        let Some(draft)=s.settings.form.clone() else {return};
        s.settings.import.busy=true;
        let task=rune::task::spawn("Read settings files",move || {
            let result=import::files(&paths,draft);
            handle.update_if(move |s:&mut UiState,_:&mut Tx| {
                if s.settings.import.ticket!=ticket || s.panel!=Some(Panel::SettingsFiles) {return false;}
                s.settings.import.busy=false;
                s.settings.import.result=Some(result);
                true
            });
        });
        if task.is_err() {
            s.settings.import.busy=false;
            s.settings.import.result=Some(Err("Could not start the settings reader.".into()));
        }
    });
}

fn review(s:&mut UiState) {
    if let Some(Ok((form,_)))=s.settings.import.result.take() {
        s.settings.form=Some(form);
        s.settings.sync_buffers();
        s.settings.editor.guide=None;
        s.settings.editor.search.replace_text("");
        s.settings.editor.review=true;
        s.panel=None;
    }
}

pub(super) fn view(state:&UiState) -> El {
    let settings=&state.settings;
    let import=&settings.import;
    let mut body=col().w_full().gap(14.0);
    if let Some(game)=state.selected_game() {
        body=body.child(text(&game.name).font(BODY_MED).color(ink()).wrap().w_full())
            .child(text(&game.work_dir).font(MONO).color(muted()).selectable(true).wrap().w_full());
    }
    if let Some(Ok((next,count)))=&import.result {
        body=body.child(text(format!("Read {count} supported values. Review the draft before applying it. No files have been changed."))
            .font(BODY.lh(19.0)).color(ink()).wrap().w_full());
        if settings.dirty() {
            body=body.child(text("Matching values in your unsaved draft will be replaced.").font(BODY).color(warn()).wrap().w_full());
        }
        if let Some(current)=&settings.form {
            let mut shown=0;
            let query=fields::normalize(&import.search.text);
            let changed:Vec<_>=fields::all().iter().filter(|f|f.raw(current)!=f.raw(next)).collect();
            if changed.len()>6 || !query.is_empty() {
                body=body.child(text_input(&import.search,BODY).key("import-search").w_full().h(35.0).px(10.0)
                    .placeholder("Find a setting",muted()).color(ink()).fill(super::theme::bg()).radius(7.0)
                    .on_edit(|s:&mut UiState|&mut s.settings.import.search));
            }
            let mut section=None;
            for field in changed.iter().copied().filter(|f| f.matches(&query)) {
                if section!=Some(field.section) {
                    section=Some(field.section);
                    if let Some((_,title))=fields::SECTIONS.iter().find(|(id,_)|*id==field.section) {
                        body=body.child(text(*title).font(BODY_MED).color(ink()));
                    }
                }
                let change=format!("{} to {}",field.display(current),field.display(next));
                let old=field.raw(current);
                body=body.child(row().w_full().gap(12.0).items_center().justify_between()
                    .child(text(field.label).font(BODY).color(ink()).wrap().shrink())
                    .child(text(change).font(BODY).color(if field.valid(&field.raw(next)) {muted()} else {warn()}).wrap().shrink())
                    .child(button(format!("keep-{}",field.key),"Keep current",ButtonKind::Ghost,true,false)
                        .on_press(move |s:&mut UiState| {
                            if let Some(Ok((draft,_)))=&mut s.settings.import.result {field.assign(draft,&old);}
                        })));
                shown+=1;
            }
            if shown==0 {body=body.child(text(if changed.is_empty() {"The selected settings already match your draft."} else {"No matching settings."}).font(BODY).color(muted()));}
        }
        for key in ["StreamlinePath","CensusDir"] {
            if settings.form.as_ref().and_then(|f|f.advanced.get(key))!=next.advanced.get(key) {
                let value=next.advanced.get(key).map_or("Automatic",String::as_str);
                body=body.child(text(format!("{key}: {value}. Only apply folders you trust.")).font(BODY).color(warn()).wrap().w_full());
            }
        }
        return body.child(row().w_full().justify_end().gap(10.0)
            .child(button("import-cancel","Cancel",ButtonKind::Secondary,false,false).on_press(|s:&mut UiState|s.settings.import.cancel()))
            .child(button("import-review","Review draft",ButtonKind::Primary,false,false).on_press(review)));
    }
    for name in [CONTROL_FILE,UI_INI,HAIR_INI] {
        body=body.child(text(name).font(MONO).color(ink()));
    }
    body=body.child(text("Choose a control JSON, a settings INI or both. Only supported values enter your draft. Original files stay untouched.")
        .font(BODY.lh(19.0)).color(muted()).wrap().w_full());
    if let Some(Err(message))=&import.result {
        body=body.child(text(message).font(BODY).color(warn()).wrap().w_full());
    }
    body.child(row().w_full().gap(10.0).justify_end()
        .child(button("profile-open-folder","Game files",ButtonKind::Secondary,false,import.busy)
            .on_press(|s:&mut UiState|{s.settings.import.cancel();s.panel=Some(Panel::Files);} ))
        .child(button("profile-import",if import.busy {"Reading..."} else {"Read settings files"},ButtonKind::Primary,false,
            import.busy || settings.form.is_none() || settings.saving).on_press(choose)))
}
