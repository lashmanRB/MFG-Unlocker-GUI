use std::time::{Duration,Instant};
use rune::{col,el,hairline,row,text,Align,Color,Cx,El,Key,KeyEvent,PointerPress,PopupEntry,PopupItem,PopupMenu,ScrollSpec,Side,Tx};
use rune::tok::TextStyle;
use super::{icons,motion,state::UiState,theme::*};

type Choose=Box<dyn FnOnce(&mut UiState,Option<&str>,&mut Tx)>;

pub(super) struct Picker {
    pub menu:PopupMenu,
    anchor:String,
    point:Option<PointerPress>,
    current:usize,
    typed:String,
    last:Instant,
    choose:Choose,
}

fn item(entry:&PopupEntry)->Option<&PopupItem> {
    if let PopupEntry::Item(i)=entry {Some(i)} else {None}
}

fn enabled(entry:&PopupEntry)->bool {item(entry).is_some_and(PopupItem::is_enabled)}

pub(super) fn is_open(s:&UiState,key:&str)->bool {
    s.picker.as_ref().is_some_and(|p|p.anchor==key)
}

pub(super) fn choice(face:El,label:El,value:&str,open:bool)->El {
    face.expanded(open).border(1.0,if open {accent()} else {line_strong()})
        .hover_border(if open {accent()} else {c("#4a5667")}).hover_fill(c("#242b36"))
        .child(motion::value(label,value))
        .child(icons::glyph(icons::CHEVRONDOWN,16.0,if open {accent()} else {muted()}))
}

impl Picker {
    pub fn new(menu:PopupMenu,anchor:&str,choose:impl FnOnce(&mut UiState,Option<&str>,&mut Tx)+'static)->Self {
        let current=menu.entries().iter().position(|e|enabled(e) && item(e).is_some_and(PopupItem::is_checked))
            .or_else(||menu.entries().iter().position(enabled)).unwrap_or(0);
        Self {menu,anchor:anchor.into(),point:None,current,typed:String::new(),last:Instant::now(),choose:Box::new(choose)}
    }

    pub(super) fn key(&self,index:usize)->String {format!("pick-{}-{index}",self.anchor)}

    pub fn show(self,s:&mut UiState,tx:&mut Tx) {
        if self.menu.entries().is_empty() {return;}
        tx.scroll_center_unless_visible_in_instant("picker-scroll",self.key(self.current));
        s.toasts.clear();
        s.picker=Some(self);
    }
}

pub(super) fn context(s:&mut UiState,tx:&mut Tx,menu:PopupMenu,point:PointerPress,choose:impl FnOnce(&mut UiState,Option<&str>,&mut Tx)+'static) {
    let mut popup=Picker::new(menu,&format!("game-row-{}",s.selected_id.as_deref().unwrap_or_default()),choose);
    popup.point=Some(point);
    popup.show(s,tx);
}

pub(super) trait Trigger {
    fn picker(self,open:impl Fn(&mut UiState,&mut Tx)+Clone+'static)->El;
}
impl Trigger for El {
fn picker(self,open:impl Fn(&mut UiState,&mut Tx)+Clone+'static)->El {
    let keyboard=open.clone();
    self.role("combobox").on_press(open).on_key(move |s:&mut UiState,e,tx| {
        if e.mods.ctrl || e.mods.cmd {return false;}
        match &e.key {
            Key::Down|Key::Up=>{keyboard(s,tx);true}
            Key::Home|Key::End|Key::PageDown|Key::PageUp|Key::Text(_)=>{
                keyboard(s,tx);
                if matches!(&e.key,Key::Text(t) if t==" ") {return true;}
                keys(s,e,tx)
            }
            _=>false,
        }
    })
}
}

fn cancel(s:&mut UiState,tx:&mut Tx) {
    if let Some(p)=s.picker.take() {tx.focus(p.anchor,false);}
}

fn select(s:&mut UiState,index:usize,tx:&mut Tx) {
    let Some(p)=s.picker.as_ref() else {return};
    let Some(i)=p.menu.entries().get(index).filter(|e|enabled(e)).and_then(item) else {return};
    let id=i.id().to_owned();
    if let Some(p)=s.picker.take() {
        tx.focus(p.anchor,false);
        (p.choose)(s,Some(&id),tx);
    }
}

pub(super) fn keys(s:&mut UiState,e:&KeyEvent,tx:&mut Tx)->bool {
    let Some(p)=&mut s.picker else {return false};
    let entries=p.menu.entries();
    let current=p.current;
    let move_by=|n:i32| {
        let mut i=current;
        for _ in 0..n.unsigned_abs() {
            let next=if n>0 {((i+1)..entries.len()).find(|&j|enabled(&entries[j]))}
                else {(0..i).rev().find(|&j|enabled(&entries[j]))};
            if let Some(next)=next {i=next;} else {break;}
        }
        i
    };
    p.current=match &e.key {
        Key::Escape=>{cancel(s,tx);return true;}
        Key::Tab=>{s.picker=None;return false;}
        Key::Enter=>{select(s,current,tx);return true;}
        Key::Text(t) if t==" "=>{select(s,current,tx);return true;}
        Key::Up=>move_by(-1),Key::Down=>move_by(1),Key::PageUp=>move_by(-5),Key::PageDown=>move_by(5),
        Key::Home=>entries.iter().position(enabled).unwrap_or(current),
        Key::End=>entries.iter().rposition(enabled).unwrap_or(current),
        Key::Text(t)=>{
            if p.last.elapsed()>Duration::from_millis(700) {p.typed.clear();}
            p.last=Instant::now();
            p.typed.push_str(&t.to_lowercase());
            entries.iter().position(|e|enabled(e) && item(e).is_some_and(|i|i.title().to_lowercase().trim_start_matches("up to ").starts_with(&p.typed))).unwrap_or(current)
        }
        _=>return true,
    };
    tx.scroll_into_view_in("picker-scroll",p.key(p.current));
    true
}

pub(super) fn overlay(root:El,p:&Picker,cx:&Cx<UiState>)->El {
    let anchor=p.anchor.as_str();
    let width=if p.point.is_some() {225.0} else if matches!(anchor,"target"|"maximum"|"limit"|"vsync") {162.0}
        else {cx.layout(anchor).map_or(162.0,|rect|rect[2].max(162.0))};
    let mut list=col().key("picker-scroll").w_full().min_h(0.0).shrink().max_h(368.0).scroll(ScrollSpec{stick_bottom:false});
    let mut longest=0;
    for (index,entry) in p.menu.entries().iter().enumerate() {
        let Some(i)=item(entry) else {list=list.child(hairline(line_strong()).w_full().my(4.0));continue};
        longest=longest.max(i.title().chars().count());
        let pointed=p.current==index;
        let color=if !i.is_enabled() {muted()} else if i.is_destructive() {danger()} else if i.is_checked() {accent_hover()} else if pointed {ink()} else {soft()};
        let mut option=row().key(p.key(index)).role("option").label(i.title().to_owned()).checked(i.is_checked())
            .disabled(!i.is_enabled()).items_center().w_full().h(33.0).px(10.0).gap(14.0).radius(5.0)
            .fill(if pointed {c("#303948")} else {Color::TRANSPARENT})
            .child(text(i.title().to_owned()).font(TextStyle::new(13.0,if i.is_checked() {550.0} else {450.0})).color(color).truncate().grow(1.0).shrink());
        if i.is_checked() {option=option.child(icons::stroke(icons::CHECK,17.0,2.0,accent()));}
        if i.is_enabled() {
            option=option.on_hover(move |s:&mut UiState|if let Some(p)=&mut s.picker {p.current=index;})
                .on_press(move |s:&mut UiState,tx:&mut Tx|select(s,index,tx));
        }
        list=list.child(option);
    }
    let width=width.max((longest as f32*7.1+63.0).min(440.0));
    let menu=col().key("picker-menu").role("listbox").label(anchor.to_owned()).w(width).max_h(380.0).min_h(0.0)
        .padding(6.0).radius(10.0).clip_rounded(10.0).fill(c("#1b212b")).border(1.0,c("#404957"))
        .shadow(9.0,26.0,c("#05080f").alpha(0.72)).child(list);
    let menu=if let Some(at)=p.point {
        menu.anchored_rect_fit([at.x,at.y,0.0,0.0],Side::Bottom,Align::Start,0.0).anchored_scope(anchor)
    } else {menu.anchored_fit(anchor,Side::Bottom,Align::End,5.0).anchored_flip_align(false)};
    let backdrop=el().key("picker-dismiss").w_full().h_full().anchored_backdrop(anchor).press_on_down().wheel_dismiss_below(true)
        .on_press(cancel).on_secondary_press(|s:&mut UiState,_,tx|cancel(s,tx));
    root.child(backdrop).child(motion::fade(menu.anchored_round(),0.42,0.51,0.51))
}
