use rune::{col,el,row,text,El,PopupMenu,Tx};
use super::picker::{Picker,Trigger};
use super::bulk_state::{self,BulkMode,BulkPhase,BulkRow,RowStatus};
use super::desk::{Desk,entry,group,separator,value,CHECKLIST};
use super::state::UiState;
use super::theme::{bg,danger,ink,muted,second,soft,success,warn,BODY,BODY_MED};
use super::{icons,settings_view,widgets};
use widgets::ButtonKind::{Danger,Primary,Secondary};

fn picker(s:&UiState,item: &BulkRow, index: usize, ticket: u64) -> El {
    let key = format!("bulk-proxy-{index}");
    let face=settings_view::action(key.clone(),format!("Proxy name for {}",item.game.name)).w(168.0).h(36.0).px(11.0).fill(bg());
    super::picker::choice(face,text(&item.choice).font(BODY_MED.mono()).color(ink()).grow(1.0).truncate(),&item.choice,super::picker::is_open(s,&key))
        .picker(move |s:&mut UiState,tx:&mut Tx| {
            let Some(batch) = s.bulk.as_ref().filter(|b|b.ticket==ticket && b.phase==BulkPhase::Names) else {return};
            let Some(item) = batch.rows.get(index) else {return};
            let menu = PopupMenu::picker(item.names.iter().map(|p| {
                let label = if p.state=="bink" {format!("{} (Bink backup)",p.name)} else {p.name.clone()};
                (p.name.clone(),label)
            }),&item.choice);
            Picker::new(menu,key.as_str(),move |s:&mut UiState,pick:Option<&str>,_| {
                let Some(batch) = s.bulk.as_mut().filter(|b|b.ticket==ticket && b.phase==BulkPhase::Names) else {return};
                let Some(item) = batch.rows.get_mut(index) else {return};
                if let Some(name) = pick.filter(|name|item.names.iter().any(|p|p.name==*name)) {item.choice=name.into();}
            }).show(s,tx);
        })
}

pub fn dialog(s: &UiState, max_width: f32, height: f32) -> El {
    let Some(batch)=&s.bulk else {return el()};
    let install = batch.mode==BulkMode::Install && !batch.reversing;
    let verb = match batch.mode {BulkMode::Install=>"Install",BulkMode::Update=>"Update",BulkMode::Uninstall=>"Uninstall"};
    let loading = batch.phase==BulkPhase::LoadingNames;
    let done = batch.phase==BulkPhase::Done;
    let running = batch.phase==BulkPhase::Running;
    let ok = batch.count(RowStatus::Ok);
    let failed = batch.count(RowStatus::Failed);
    let skipped = batch.count(RowStatus::Skipped);
    let total = batch.rows.len();
    let eligible = total-skipped;
    let ready = batch.ready();
    let title = if batch.reversing {if done {"Undo results"} else {"Undo batch"}.into()}
        else {format!("{verb} {}",if done {"results"} else if batch.mode==BulkMode::Update {"all"} else {"selected"})};
    let subtitle = if done {format!("{ok} completed / {failed} failed / {skipped} skipped")}
        else if loading {"Checking game folders".into()}
        else {format!("{total} {} / {eligible} ready",if total==1 {"game"} else {"games"})};
    let mut body = col().key(if done {"bulk-results"} else {"bulk-review"}).gap(15.0);
    if done {
        if batch.prior_count()>0 {
            body=body.child(settings_view::notice(format!("Undo batch also includes {} completed before retrying.",batch.prior_count())));
        }
        if failed>0 {
            body=body.child(row().w_full().child(widgets::button_with_icon("bulk-retry","Retry failed",Secondary,false,false,
                Some(icons::glyph(icons::REFRESHCW,16.0,soft()))).h(36.0).on_press(bulk_state::retry)));
        }
    } else {
        let status = if loading {"Reading the game folders...".into()}
            else if running {
                batch.rows.iter().find(|r|r.status==RowStatus::Running).map_or_else(||format!("{} of {eligible}",ok+failed),
                    |r|format!("{} of {eligible} / {}",ok+failed+1,r.game.name))
            } else {"Only eligible games will change. Each row runs independently. Close running games before continuing.".into()};
        let fraction = (ok+failed) as f32 / eligible.max(1) as f32;
        let pad = if max_width < 640.0 {20.0} else {24.0};
        body=body.child(text(status).font(BODY.lh(20.0)).color(soft()).wrap().w_full())
            .child(super::view::progress_bar("bulk-progress",max_width.min(770.0)-pad*2.0,fraction));
    }
    if !loading {
        let mut list=group(s).key("bulk-rows");
        for (index,item) in batch.rows.iter().enumerate() {
            if index>0 {list=list.child(separator());}
            let (icon,label,color) = match item.status {
                RowStatus::Skipped => (icons::TRIANGLEALERT,"Skipped",warn()),
                RowStatus::Failed => (icons::CIRCLEALERT,"Failed",danger()),
                RowStatus::Ok => (icons::CIRCLECHECK,item.outcome.as_str(),success()),
                RowStatus::Running => (icons::LOADERCIRCLE,"Working",second()),
                RowStatus::Pending if running => (super::desk::CLOCK,"Waiting",muted()),
                RowStatus::Pending => (icons::HARDDRIVE,"Ready",soft()),
            };
            let picking = batch.phase==BulkPhase::Names && item.status==RowStatus::Pending;
            let control = if picking {picker(s,item,index,batch.ticket)} else {value(label,color)};
            let mut hint = item.message.clone().unwrap_or_else(||item.subtitle.clone());
            if install && item.message.is_none() {
                if !picking {hint.push_str(&format!(" / {}",item.choice));}
                if item.streamline {hint.push_str(" / Include Streamline");}
                if item.choice.starts_with("bink") {hint.push_str(" / Back up original video library");}
            }
            list=list.child(entry(icon,&item.game.name,&hint,control).key(format!("bulk-row-{index}")));
        }
        body=body.child(list);
    }
    let mut footer=row().w_full().items_center().gap(9.0).justify_end();
    if done {
        if batch.can_undo() {
            footer=footer.child(widgets::minor("bulk-undo","Undo batch",icons::UNDO2,soft()).disabled(bulk_state::busy(s)).on_press(bulk_state::undo)).child(el().grow(1.0));
        }
        footer=footer.child(widgets::button("bulk-close","Done",Primary,false,false).h(38.0).px(18.0).on_press(bulk_state::close));
    } else if running {
        footer=footer.child(value(format!("{} of {eligible} completed",ok+failed),soft()));
    } else {
        footer=footer.child(widgets::button("bulk-cancel","Cancel",Secondary,false,false).h(38.0).px(16.0).autofocus().on_press(bulk_state::close))
            .child(widgets::button(match batch.mode {BulkMode::Install=>"bulk-install-start",BulkMode::Update=>"bulk-update-start",BulkMode::Uninstall=>"bulk-uninstall-start"},format!("{} {ready}",if batch.reversing {"Undo"} else {verb}),
                if batch.mode==BulkMode::Uninstall {Danger} else {Primary},false,ready==0 || bulk_state::busy(s)).h(38.0).px(16.0).on_press(bulk_state::start_run));
    }
    let icon=if done {CHECKLIST} else if batch.mode==BulkMode::Uninstall {icons::TRASH} else {icons::DOWNLOAD};
    let origin=if batch.mode==BulkMode::Update {"update-all"} else {"mark-games"};
    Desk {title:&title,icon,subtitle,origin,tabs:None,body,footer}.show(s,max_width+32.0,height)
}
