use rune::{col,el,hairline,row,text,Color,El,ScrollSpec,Tx};
use rune::tok::TextStyle;
use super::state::{Panel,UiState};
use super::settings_view::action;
use super::theme::{accent,c,dock,ink,line_strong,muted,raised,soft,success,warn,BODY,BODY_MED};
use super::{icons,preferences_view,widgets};
use widgets::ButtonKind::{Ghost,Primary};

pub(super) const CHECKLIST:&str="M11 6L21 6 M11 12L21 12 M11 18L21 18 M3 7.393C3 7.393 4 8.045 4.5 9C4.5 9 6 5.25 8 4 M3 18.393C3 18.393 4 19.045 4.5 20C4.5 20 6 16.25 8 15";
pub(super) const MONITOR:&str="M14 21H16M14 21C13.172 21 12.5 20.328 12.5 19.5V17L12 17M14 21H10M10 21H8M10 21C10.828 21 11.5 20.328 11.5 19.5V17L12 17M12 17V21 M16 3H8C5.172 3 3.757 3 2.879 3.879C2 4.757 2 6.172 2 9V11C2 13.828 2 15.243 2.879 16.121C3.757 17 5.172 17 8 17H16C18.828 17 20.243 17 21.121 16.121C22 15.243 22 13.828 22 11V9C22 6.172 22 4.757 21.121 3.879C20.243 3 18.828 3 16 3Z";
pub(super) const CLOCK:&str="M22 12A10 10 0 1 1 2 12A10 10 0 1 1 22 12 M12 8V12L14 14";
const LABEL:TextStyle=TextStyle::new(14.0,540.0);

pub(super) fn group(s:&UiState) -> El {
    preferences_view::texture(col().w_full().px(16.0).radius(12.0).border(1.0,line_strong()).fill(raised()),s.prefs.grain,160.0)
}

pub(super) fn entry(icon:&str,label:&str,hint:&str,value:El) -> El {
    let mut copy=col().min_w(0.0).grow(1.0).shrink().gap(4.0).child(text(label).font(LABEL).color(ink()).wrap().w_full());
    if !hint.is_empty() {copy=copy.child(text(hint).font(BODY.lh(18.5)).color(c("#abb7c8")).wrap().w_full());}
    row().w_full().items_center().gap(12.0).py(11.0).min_h(44.0)
        .child(icons::glyph(icon,17.0,muted())).child(copy).child(value)
}

pub(super) fn value(label:impl Into<String>,color:Color) -> El {
    let label=label.into();
    text(&label).font(TextStyle::new(13.0,510.0)).color(color).max_w(195.0).shrink().truncate().help(label)
}

pub(super) fn result(title:&str,detail:&str,color:Color) -> El {
    row().w_full().items_start().gap(12.0).py(4.0)
        .child(icons::glyph(if color==success() {icons::CIRCLECHECK} else if color==warn() {icons::TRIANGLEALERT} else {icons::INFO},21.0,color))
        .child(col().grow(1.0).min_w(0.0).shrink().gap(6.0)
            .child(text(title).font(TextStyle::new(18.0,580.0).tracking(-0.4)).color(ink()).wrap().w_full())
            .child(text(detail).font(TextStyle::new(13.5,450.0).lh(20.0)).color(soft()).wrap().w_full()))
}

pub(super) fn separator() -> El {hairline(line_strong()).w_full()}

pub(super) fn tab(panel:Panel,label:&str,icon:&str,active:bool) -> El {
    widgets::tab(format!("desk-{panel:?}"),label,Some(icon),active)
        .on_press(move |s:&mut UiState|s.panel=Some(panel))
}

pub(super) fn close(s:&mut UiState,_:&mut Tx) {
    if s.bulk.is_some() {super::bulk_state::close(s);return;}
    if s.app_update.is_some() {super::state::dismiss_app_update(s);return;}
    if s.install_dialog != super::state::InstallDialogMode::None {s.cancel_install_dialog();return;}
    if s.picker.take().is_some() {return;}
    if matches!(s.panel,Some(Panel::Install|Panel::Executable|Panel::Files)) {
        if s.applying_exe {return;}
        super::install_panel::discard(s);
    }
    if s.panel==Some(Panel::AddGame) && s.adding || s.sources.merging {return;}
    if s.panel==Some(Panel::ReviewLibrary) {s.sources.review=None;}
    s.panel=None;
}

pub(super) fn actions(secondary:Option<El>,back:Option<Panel>) -> El {
    let mut bar=row().w_full().items_center().gap(9.0);
    if let Some(button)=secondary {bar=bar.child(button);}
    bar.child(el().grow(1.0)).child(widgets::button("desk-done",if back.is_some() {"Back"} else {"Done"},Primary,false,false)
        .h(38.0).px(18.0).on_press(move |s:&mut UiState|s.panel=back))
}

pub(super) fn link(key:&str,label:&str,url:&str) -> El {
    let target=url.to_owned();
    widgets::button(key,label,Ghost,false,false).help(target.clone()).on_press(move |_:&mut UiState,tx:&mut Tx|{let _=tx.open_url(&target);})
}

pub(super) struct Desk<'a> {
    pub title:&'a str,
    pub icon:&'a str,
    pub subtitle:String,
    pub origin:&'a str,
    pub tabs:Option<El>,
    pub body:El,
    pub footer:El,
}

impl Desk<'_> {
    pub(super) fn show(self,s:&UiState,width:f32,height:f32) -> El {
        let pad=if width<672.0 {20.0} else {24.0};
        let header=2.0*pad+46.0;
        let h=if self.tabs.is_some() {header+47.0} else {header};
        let busy = s.install_busy.is_some() || s.bulk.as_ref().is_some_and(|b|b.phase==super::bulk_state::BulkPhase::Running);
        let mut frame=preferences_view::texture(col().key("desk-dialog").w((width-32.0).min(770.0)).radius(16.0).clip_rounded(16.0).fill(dock()).border(1.0,c("#394150")),s.prefs.grain,160.0)
            .modal_tx(true,close).on_escape(close).focus_return(self.origin.to_owned())
            .child(col().w_full().h(header).padding(pad).pr(pad+44.0).gap(5.0)
                .child(row().w_full().h(24.0).items_center().gap(10.0)
                    .child(icons::glyph(self.icon,21.0,accent()))
                    .child(text(self.title).font(TextStyle::new(21.0,600.0).tracking(-0.6)).color(ink()).grow(1.0).shrink().truncate()))
                .child(text(self.subtitle).font(BODY_MED.lh(17.0)).color(muted()).w_full().truncate())
                .child(if busy {el().absolute(0.0,0.0)} else {action("panel-close","Close").pin(None,Some(pad),Some(pad),None).size(34.0,34.0).center().child(icons::glyph(icons::X,21.0,soft())).on_press(close)}));
        if let Some(tabs)=self.tabs {frame=frame.child(tabs.key("desk-tabs").px(pad).h(47.0));}
        frame=frame.child(separator())
            .child(super::motion::tab(col()).key(format!("desk-scroll-{:?}",s.panel)).w_full().max_h((height*0.81-h-69.0).max(116.0))
                .scroll(ScrollSpec{stick_bottom:false})
                .child(col().key("desk-content").w_full().padding(pad).child(self.body.w_full())))
            .child(separator()).child(self.footer.px(pad).h(67.0).fill(raised()));
        super::motion::modal(el().key("desk-shade").pin(Some(0.0),Some(0.0),Some(0.0),Some(0.0)).center(),c("#030610").alpha(0.75),frame)
    }
}
