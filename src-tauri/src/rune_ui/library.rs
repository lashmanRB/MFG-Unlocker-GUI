use rune::{col,row,text,El,Key,KeyEvent,Tx};
use super::state::{InstallDialogMode,RailFilter,UiState,WorkspaceTab};
use super::theme::{accent,ink,muted,raised,soft,hover,BODY,BODY_MED,MONO_SMALL};
use super::{icons,widgets};

const FILTERS:&[(RailFilter,&str)]=&[
    (RailFilter::All,"All games"), (RailFilter::Supported,"Compatible"),
    (RailFilter::SceneFeed,"No DLSS"), (RailFilter::Notes,"Community notes"),
    (RailFilter::Attention,"Needs attention"), (RailFilter::Updates,"Update available"),
];

pub(super) fn query(value:&str) -> String {
    value.chars().flat_map(char::to_lowercase).filter(|c|c.is_alphanumeric()).map(|c|match c {
        'à'|'á'|'â'|'ã'|'ä'|'å'|'ą'=>'a', 'ç'|'č'|'ć'=>'c', 'ď'=>'d', 'è'|'é'|'ê'|'ë'|'ę'|'ě'=>'e',
        'ì'|'í'|'î'|'ï'=>'i', 'ł'=>'l', 'ñ'|'ń'|'ň'=>'n', 'ò'|'ó'|'ô'|'õ'|'ö'|'ø'|'ő'=>'o',
        'ř'=>'r','ś'|'š'=>'s','ť'=>'t','ù'|'ú'|'û'|'ü'|'ů'|'ű'=>'u','ý'|'ÿ'=>'y','ž'|'ź'|'ż'=>'z',other=>other,
    }).collect()
}

pub(super) fn filter_name(filter:RailFilter) -> &'static str {
    FILTERS.iter().find(|(id,_)|*id==filter).map_or("All games",|(_,title)|*title)
}

pub(super) fn filters(s:&UiState) -> El {
    let mut list=col().w_full().gap(6.0)
        .child(text("Compatibility is checked separately from installation status.").font(BODY).color(muted()).w_full().wrap())
        .child(text("Compatibility").font(BODY_MED).color(soft()).pt(10.0));
    for &(id,title) in FILTERS {
        let active=id==s.compatibility;
        let detail=match id {
            RailFilter::SceneFeed=>"Scene feed and potential DirectX candidates",
            RailFilter::Attention=>"Unsupported, reported broken or questionable executable",
            _=>"",
        };
        let mut copy=col().grow(1.0).shrink().gap(3.0).child(text(title).font(BODY_MED).color(ink()));
        if !detail.is_empty() {copy=copy.child(text(detail).font(BODY).color(muted()).w_full().wrap());}
        list=list.child(row().key(format!("fit-{id:?}")).role("radio").label(title).checked(active).focusable(true).press_on_return()
            .w_full().px(12.0).py(10.0).items_center().gap(10.0).radius(8.0).fill(raised()).hover_fill(hover())
            .child(icons::glyph(if active {icons::CHECK} else {icons::LAYERS},17.0,if active {accent()} else {muted()}))
            .child(copy).child(text(s.filter_count(id).to_string()).font(MONO_SMALL).color(soft()))
            .on_press(move |s:&mut UiState,tx:&mut Tx| {
                s.compatibility=id;
                s.filter=RailFilter::All;
                s.search.replace_text("");
                s.panel=None;
                refresh(s,tx);
            }));
    }
    list.child(text("The filter button stays orange while a compatibility filter is active. Choose All games to clear it.").font(BODY).color(muted()).wrap().w_full().py(10.0))
        .child(row().w_full().justify_end().child(widgets::button("filters-close","Close",widgets::ButtonKind::Secondary,false,false).on_press(|s:&mut UiState|s.panel=None)))
}

pub(super) fn choose(s:&mut UiState,id:&str) {
    let marks=s.marking.then(||std::mem::take(&mut s.selected_ids));
    let tab=s.tab;
    s.select_game(id);
    if tab==WorkspaceTab::Settings {s.tab=tab;}
    if let Some(ids)=marks {s.selected_ids=ids;}
}

pub(super) fn refresh(s:&mut UiState,tx:&mut Tx) {
    if s.settings.saving {return;}
    s.last_search.clone_from(&s.search.text);
    s.list_revision=s.list_revision.wrapping_add(1);
    let visible=s.visible_games();
    let Some(first)=visible.first() else {return};
    let selected=visible.iter().position(|g|Some(&g.id)==s.selected_id.as_ref());
    let capacity=s.list_capacity.max(1);
    let start=selected.unwrap_or(0).min(visible.len().saturating_sub(capacity)).saturating_sub(1);
    let intro=start..start+capacity+2;
    if selected.is_none() {
        let id=first.id.clone();
        choose(s,&id);
    }
    s.list_intro=intro;
    if let Some(id)=&s.selected_id {tx.scroll_center_in_instant("rail-scroll",format!("game-row-{id}"));}
}

pub(super) fn select_all(s:&mut UiState) {
    let visible=s.visible_games().into_iter().map(|g|g.id.clone()).collect::<Vec<_>>();
    if !s.marking {s.selected_ids.clear();}
    s.marking=true;
    for id in visible {if !s.selected_ids.contains(&id) {s.selected_ids.push(id);}}
}

pub(super) fn keys(s:&mut UiState,e:&KeyEvent,tx:&mut Tx) -> bool {
    if s.panel.is_some() || s.bulk.is_some() || s.pending_intent.is_some() || s.app_update.is_some()
        || s.install_dialog!=InstallDialogMode::None || s.tab==WorkspaceTab::Diagnostics {return false;}
    if s.marking && matches!(e.key,Key::Escape) {s.clear_selection();return true;}
    let search=tx.focused()==Some("rail-search");
    if search && matches!(e.key,Key::Escape) {s.search.replace_text("");refresh(s,tx);return true;}
    if search && matches!(e.key,Key::Down|Key::Enter) {
        refresh(s,tx);
        if let Some(id)=&s.selected_id {tx.focus_when_shown(format!("game-row-{id}"),true);}
        return true;
    }
    if !tx.focused().is_some_and(|key|key.starts_with("game-row-")) {return false;}
    if (e.mods.ctrl || e.mods.cmd) && e.is_command('a') {select_all(s);return true;}
    if !matches!(e.key,Key::Up|Key::Down|Key::Home|Key::End) {return false;}
    let games=s.visible_games();
    let index=games.iter().position(|g|Some(&g.id)==s.selected_id.as_ref()).unwrap_or_default();
    let next=match e.key {Key::Up=>index.saturating_sub(1),Key::Down=>index+1,Key::Home=>0,_=>games.len().saturating_sub(1)};
    if let Some(id)=games.get(next).map(|g|g.id.clone()) {
        choose(s,&id);
        tx.scroll_center_unless_visible_in_instant("rail-scroll",format!("game-row-{id}"));
        tx.focus_when_shown(format!("game-row-{id}"),true);
    }
    true
}
