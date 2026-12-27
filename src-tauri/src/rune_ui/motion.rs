use std::time::{Duration, Instant};
use rune::{Beat, Color, Curve, Easing, El, Pick, PointerButton, Sequence, Tx, el, row};
use super::{state::{UiState, WorkspaceTab}, theme::*};

pub(super) const HOVER: Curve = Curve::tween(0.54, Easing::cubic(0.16, 0.85, 0.23, 1.0));
const DOT: Curve = Curve::tween(0.52, Easing::cubic(0.24, 0.84, 0.19, 1.0));
const DISSOLVE: Easing = Easing::cubic(0.32,0.08,0.23,1.0);
const OUT: Easing = Easing::cubic(0.18,0.78,0.26,1.0);

pub(super) fn fade(face:El, from:f32, enter:f32, exit:f32) -> El {
    let mut transition=rune::Transition::opacity();
    transition.insertion.opacity=from;
    let leave=if exit==0.0 {rune::Anim::INSTANT} else {Curve::tween(exit,OUT).into()};
    face.frame_motion(rune::Anim::INSTANT).transition(transition)
        .transition_motion(Curve::tween(enter,OUT),leave)
}

pub(super) fn modal(shell:El, tint:Color, dialog:El) -> El {
    let shade=el().key("scrim").pin(Some(0.0),Some(0.0),Some(0.0),Some(0.0)).fill(tint).inert();
    // The two layers enter separately but leave together as one inert surface.
    shell.transition(rune::Transition::asymmetric(rune::Transition::identity(),rune::Transition::opacity()))
        .transition_motion(rune::Anim::INSTANT,Curve::tween(0.53,OUT))
        .child(fade(shade,0.0,0.54,0.0)).child(fade(dialog,0.0,0.61,0.0))
}

pub(super) fn tab(body:El) -> El {fade(body,0.3,0.58,0.0)}

pub(super) fn value(label:El, key:&str) -> El {
    fade(label.key(format!("value-{key}")),0.4,0.56,0.0).enter_in_instant()
}

pub(super) fn level(face:El,key:impl Into<String>,color:Color,tint:Color,duration:f32,radius:f32)->El {
    let rest=el().key(key.into()).pin(Some(0.0),Some(0.0),Some(0.0),Some(0.0)).inert().radius(radius).fill(color);
    face.radius(radius).fill(tint).child(fade(rest,0.0,duration,0.0).enter_in_instant())
}

pub(super) fn library_row(face:El, index:usize, searching:bool) -> El {
    const FILTER: &[Beat]=&[Beat::new(0.0).opacity(0.3),Beat::new(0.56).easing(OUT)];
    const SEARCH: &[Beat]=&[Beat::new(0.0).opacity(0.72),Beat::new(0.56).easing(OUT)];
    face.sequence(Sequence::new(if searching {SEARCH} else {FILTER}).delay(index.min(8) as f64*0.012))
}

pub(super) fn fields(mut body:El) -> El {
    for (i,piece) in body.children.iter_mut().take(9).enumerate() {
        if piece.key_ref()==Some("setup-progress") {continue;}
        *piece=fade(std::mem::replace(piece,el()),0.38,0.54,0.0).enter_delay(i.min(4) as f32*0.022);
    }
    body
}

#[derive(Default)]
pub(super) struct Reveal {
    pub system_still: std::cell::Cell<bool>,
    pub image: Option<u32>,
    pub previous: Option<u32>,
    art_start: Option<f64>,
    pub exposure: Option<f32>,
    chart: Option<String>,
    pub chart_visible: [bool;2],
    visibility_pending: bool,
    diagnostics: bool,
    trace_start: Option<f64>,
    elapsed: f32,
}

impl Reveal {
    pub fn trace(&self, diagnostics:bool, delay:f32) -> f32 {
        if self.trace_start.is_none() || self.diagnostics!=diagnostics || self.system_still.get() {return 1.0;}
        DISSOLVE.eval(((self.elapsed-delay)/0.87).clamp(0.0,1.0))
    }

    fn image_changed(&mut self, id:Option<u32>, now:f64) {
        if self.image!=id {
            self.previous=self.image;
            self.image=id;
            self.art_start=Some(now);
        }
    }
}

pub(super) fn animate(s:&mut UiState, now:f64, tx:&mut Tx) -> bool {
    let game=s.selected_game();
    let app=game.and_then(|g|g.app_id);
    let banner=super::artwork::current(s,app);
    let pending=app.is_some() && banner.is_none() && !s.fixture_mode && s.handle.is_some();
    let image=app.filter(|_|banner.is_some_and(|b|b.hero.is_some()));
    let diagnostics=s.tab==WorkspaceTab::Diagnostics && s.diag.page==super::diagnostics_state::Page::Overview;
    let chart=s.selected_id.as_deref().filter(|id| game.is_some_and(|g|g.install.is_some())
        && s.sessions.runs.get(*id).is_some_and(|r|r.failure.is_none() && r.readings.len()>1));
    let r=&mut s.reveal;
    let active=r.trace_start.is_some() || r.art_start.is_some();
    if !pending {r.image_changed(image,now);}
    if chart!=r.chart.as_deref() || diagnostics!=r.diagnostics {
        let visible=diagnostics || (chart!=r.chart.as_deref() && s.tab==WorkspaceTab::Overview);
        r.chart=chart.map(str::to_owned);
        r.diagnostics=diagnostics;
        r.trace_start=chart.filter(|_|visible).map(|_|now);
        r.visibility_pending=true;
    }
    let still=s.prefs.still || r.system_still.get();
    if let Some(start)=r.trace_start {
        r.elapsed=(now-start) as f32;
        // The first on_visible report arrives after the next poll, not at mount.
        let hidden=!r.visibility_pending && !r.chart_visible[usize::from(diagnostics)];
        if r.elapsed>0.0 {r.visibility_pending=false;}
        if still || hidden || s.sessions.cursor.is_some() || r.elapsed>=0.93 {r.trace_start=None;}
    }
    if let Some(start)=r.art_start {
        let t=((now-start)/if r.image.is_some() {0.82} else {0.89}) as f32;
        if still || t>=1.0 {
            r.art_start=None;
            r.previous=None;
            r.exposure=None;
        } else {r.exposure=Some(DISSOLVE.eval(t));}
    }
    if r.trace_start.is_some() || r.art_start.is_some() {
        tx.wake_after(Duration::ZERO);
        return true;
    }
    active
}

// Rune clamps stop positions. Sample both boundaries before dropping off-screen stops.
fn stops(at:f32, ramp:&[(f32,f32)]) -> Vec<(f32,f32)> {
    let sample=|x:f32| {
        let t=x-at;
        for pair in ramp.windows(2) {
            let (start,low)=pair[0];
            let (end,high)=pair[1];
            if t<=end {return low+(high-low)*((t-start)/(end-start)).clamp(0.0,1.0);}
        }
        ramp[ramp.len()-1].1
    };
    let mut list=vec![(0.0,sample(0.0))];
    for &(x,a) in ramp {if x+at>0.0 && x+at<1.0 {list.push((x+at,a));}}
    list.push((1.0,sample(1.0)));
    list
}

pub(super) fn develop(photo:El, t:f32, w:f32, h:f32) -> El {
    let angle=116.0_f32.to_radians();
    let at=t*1.48-0.24;
    let mask=stops(at,&[(-0.24,1.0),(-0.10,13.0/15.0),(0.10,2.0/15.0),(0.24,0.0)]);
    let mut layer=el().absolute(0.0,0.0).size(w,h).instant_changes().child(photo.mask_linear(angle,mask));
    for (color,ramp) in [("#aedaff",[(-0.18,0.0),(-0.06,18.0/255.0),(0.0,0.0)]),
                         ("#ffe0bd",[(-0.06,0.0),(0.0,41.0/255.0),(0.14,0.0)])] {
        let glow=stops(at,&ramp).into_iter().map(|(x,a)|(x,c(color).alpha(a))).collect::<Vec<_>>();
        layer=layer.child(el().absolute(0.0,0.0).size(w,h).linear_gradient(angle,glow));
    }
    layer
}
const LIGHT: &[Beat] = &[
    Beat::new(0.0).opacity(0.85),
    Beat::new(0.53).opacity(0.0).easing(Easing::cubic(0.18, 0.78, 0.26, 1.0)),
];

pub(super) struct Light {
    key: String,
    pub center: [f32;2],
    size: [f32;2],
    until: Instant,
    serial: u32,
}

fn light(s:&mut UiState, tx:&mut Tx, key:&str, [_,_,w,h]:[f32;4], point:Option<[f32;2]>) {
    if s.prefs.still || w<=0.0 || h<=0.0 || key.starts_with("rate-") || key.starts_with("settings-multiplier-") {return;}
    let center=point.map_or([0.5,0.5],|[x,y]|[x/w,y/h]);
    let serial=s.light.as_ref().map_or(0,|l|l.serial.wrapping_add(1));
    let duration=Duration::from_millis(530);
    s.light=Some(Light {key:key.to_owned(),center,size:[w,h],until:Instant::now()+duration,serial});
    tx.wake_after(duration);
}

pub(super) fn keyboard(tx:&mut Tx) {
    if tx.key_repeat() {return;}
    if let Some(key)=tx.focused().map(str::to_owned) {
        tx.read_layout(key.clone(), move |s:&mut UiState, rect, tx| {
            if let Some(bounds)=rect {light(s,tx,&key,bounds,None);}
        });
    }
}

// Window observers behind a modal don't receive its presses.
fn observe(face:El) -> El {
    face.on_any_press(|_:&mut UiState,button,p,tx| {
        if button!=PointerButton::Primary {return;}
        tx.element_at_with(p.window_x,p.window_y,Pick::new().interactive(true),|s:&mut UiState,hit,tx| {
            if let Some(hit)=hit {
                if let Some(key)=hit.key() {light(s,tx,key,hit.rect(),Some(hit.local()));}
            }
        });
    })
}

pub(super) fn controls(mut root:El, light:Option<&Light>) -> El {
    fn visit(face:&mut El, light:Option<&Light>) {
        if face.handlers.modal.is_some() {*face=observe(std::mem::replace(face,el()));}
        if face.cold.focus.disabled {return;}
        for child in &mut face.children {visit(child,light);}
        let Some(l)=light else {return};
        if face.key_ref()!=Some(l.key.as_str()) || !matches!(face.role_name(),"button"|"radio"|"option"|"tab"|"combobox") {return;}
        let inline=face.vis.radius==0.0;
        if inline && face.role_name()=="combobox" {return;}
        let pad=if inline {6.0} else {0.0};
        let center=[(l.center[0]*l.size[0]+pad)/(l.size[0]+2.0*pad),l.center[1]];
        face.children.push(el().key(format!("button-light-{}",l.serial)).inert().transition(rune::Transition::none())
            .pin(Some(-pad),Some(0.0),Some(-pad),Some(0.0)).radius(if inline {7.0} else {face.vis.radius})
            .radial_gradient(center,[l.size[0]*0.75,l.size[1]*1.35],[(0.0,c("#fff1dd").alpha(38.0/255.0)),(1.0,Color::TRANSPARENT)])
            .border(if inline {0.0} else {1.0},c("#ffcfaa").alpha(0.2)).sequence(Sequence::new(LIGHT)));
    }
    visit(&mut root,light);
    observe(root)
}

pub(super) fn switch(on: bool, small: bool) -> El {
    let (w,h) = if small {(39.0,23.0)} else {(42.0,24.0)};
    track(on,w,h)
}

pub(super) fn track(on:bool,w:f32,h:f32) -> El {
    let d = h-6.0;
    let dot = |key, x, color, visible| el().key(key).absolute(x,3.0).size(d,d).radius(d/2.0)
        .fill(color).opacity(if visible {1.0} else {0.0}).opacity_motion(DOT).opacity_in_unprompted();
    el().size(w,h).radius(h/2.0).fill(c("#48505c")).hover_fill(c("#5b6574")).hover_group_pointer()
        .child(el().absolute(0.0,0.0).size(w,h).radius(h/2.0).fill(accent()).group_fill(accent_hover())
            .opacity(if on {1.0} else {0.0}).opacity_motion(HOVER).opacity_in_unprompted())
        .child(dot("off-dot",3.0,ink(),!on))
        .child(dot("on-dot",w-d-3.0,accent_ink(),on))
}

const MARK: &[Beat] = &[
    Beat::new(0.0).opacity(0.0),
    Beat::new(0.1387).opacity(0.95).easing(Easing::EASE_OUT),
    Beat::new(0.4161).opacity(0.80).easing(Easing::EASE_OUT),
    Beat::new(0.730).opacity(0.0).easing(Easing::EASE_OUT),
];

pub(super) struct Marks {
    game: Option<String>,
    tab: WorkspaceTab,
    rate: u32,
    until: Instant,
}

pub(super) fn flash(s: &mut UiState, tx: &mut Tx, rate: u32) {
    if s.prefs.still || !(1..=6).contains(&rate) {return;}
    let duration = Duration::from_millis(730 + 44 * u64::from(rate-1));
    s.marks = Some(Marks {game:s.selected_id.clone(), tab:s.tab, rate, until:Instant::now()+duration});
    tx.wake_after(duration);
}

pub(super) fn expire(s: &mut UiState) -> bool {
    let clear=s.light.as_ref().is_some_and(|l|s.prefs.still || Instant::now()>=l.until);
    if clear {s.light=None;}
    if s.marks.as_ref().is_some_and(|m| m.tab != s.tab || m.game != s.selected_id || s.prefs.still || Instant::now() >= m.until) {
        s.marks = None;
        return true;
    }
    clear
}

pub(super) fn marks(s: &UiState, face: El, rate: u32, bottom: f32) -> El {
    let Some(m) = &s.marks else {return face};
    if m.rate != rate || m.tab != s.tab || m.game != s.selected_id || s.prefs.still {return face;}
    let mut group = row().key("frame-marks").transition(rune::Transition::none()).instant_entrances().pin(Some(0.0),None,Some(0.0),Some(bottom))
        .h(2.0).gap(2.0).justify_center();
    for i in 0..rate {
        group = group.child(el().key(format!("mark-{i}")).size(5.0,2.0).radius(1.0)
            .fill(if i==0 {second()} else {accent()}).sequence(Sequence::new(MARK).delay(f64::from(i)*0.044)));
    }
    face.child(group)
}
