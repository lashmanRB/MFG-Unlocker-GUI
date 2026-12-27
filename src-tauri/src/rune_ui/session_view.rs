use rune::{canvas, col, el, row, text, Color, El, Key, KeyEvent, LineCap, Shape, ShapeGradient, Tx};
use rune::tok::TextStyle;
use super::format::relative_time;
use super::icons;
use super::sessions::{Failure, Reading, Run};
use super::state::{ToastTone, UiState};
use super::theme::{accent, bg, c, dim, ink, muted, second, soft, success, warn, BODY, BODY_12, SMALL};

fn duration(seconds:u64) -> String {
    match (seconds/60,seconds%60) {
        (0,s)=>format!("{s}s"),
        (m,0)=>format!("{m} min"),
        (m,s)=>format!("{m}m {s:02}s"),
    }
}

pub(super) fn when(run:&Run) -> String {
    let age=if run.example {"Example".into()} else if let Some(p)=run.readings.last() {relative_time(p.time)} else {relative_time(run.modified)};
    if run.duration()==0 {age} else {format!("{age}   /   {}",duration(run.duration()))}
}

pub(super) fn copy_report(s:&mut UiState,tx:&mut Tx) {
    let Some(game)=s.selected_game() else {return};
    let Some(run)=s.sessions.runs.get(&game.id) else {return};
    let details=if let Some(f)=&run.failure {
        format!("{} ({})\n{}\n\n{}",f.title,f.code,f.reason,f.excerpt)
    } else if !run.readings.is_empty() {
        let avg=run.average();
        let latency=avg.latency.map_or_else(||"Not measured".to_owned(),|v|format!("{v:.1} ms"));
        format!("{} samples\nDisplayed: {:.1} FPS\nRendered: {:.1} FPS\nLatency: {latency}",run.readings.len(),avg.displayed,avg.rendered)
    } else {"No performance samples recorded.".to_owned()};
    let mut report=format!("{}\n{}",game.name,when(run));
    if let Some(mode)=&run.requested {report.push_str(&format!("\nRequested: {mode}"));}
    if let Some(api)=&run.graphics {report.push_str(&format!("\nGraphics: {api}"));}
    if let Some(log)=&run.log {report.push_str(&format!("\nLog: {log}"));}
    tx.copy(format!("{report}\n{details}"));
    s.push_toast(tx,ToastTone::Ok,"Session report copied");
}

fn message(title:&str,body:&str,failed:bool) -> El {
    let (path,color)=if failed {(icons::TRIANGLEALERT,warn())} else {(icons::INFO,muted())};
    row().w_full().gap(10.0).items_start().child(icons::glyph(path,18.0,color))
        .child(col().grow(1.0).shrink().min_w(0.0).gap(6.0)
            .child(text(title.to_owned()).font(TextStyle::new(15.0,570.0)).color(if failed {warn()} else {ink()}))
            .child(text(body.to_owned()).font(BODY.lh(19.0)).color(soft()).wrap().w_full()))
}

fn failed_run(failure:&Failure) -> El {
    let mut list=col().w_full().gap(12.0).child(message(failure.title,failure.reason,true));
    for (i,(stage,detail)) in failure.stages.iter().enumerate() {
        let blocked=i+1==failure.stages.len();
        let (path,color)=if blocked {(icons::TRIANGLEALERT,warn())} else {(icons::CIRCLECHECK,success())};
        list=list.child(super::motion::fade(row(),0.3,0.62,0.0).enter_delay(0.06+i as f32*0.044).w_full().key(format!("stage-{i}")).items_center().gap(9.0)
            .child(icons::glyph(path,16.0,color))
            .child(text(stage).font(BODY).color(if blocked {ink()} else {soft()}).truncate().shrink())
            .child(el().grow(1.0)).child(text(detail).font(SMALL.mono()).color(muted()).shrink().truncate().help(detail.clone())));
    }
    list
}

fn metric(label:&str,color:Option<Color>,value:String,unit:&str,size:f32) -> El {
    let mut key=row().items_center().gap(6.0);
    if let Some(tint)=color {key=key.child(el().size(7.0,7.0).radius(3.5).fill(tint));}
    col().gap(3.0).shrink().child(key.child(text(label.to_owned()).font(TextStyle::new(13.0,450.0)).color(soft())))
        .child(row().items_end().gap(6.0)
            .child(text(value).font(TextStyle::new(size,540.0).tracking(-size*0.04)).color(ink()))
            .child(text(unit.to_owned()).font(TextStyle::new(13.0,500.0)).color(muted()).mb(4.0)))
}

fn metrics(p:Reading,width:f32) -> El {
    let size=if width<380.0 {24.0} else {(width*0.08).clamp(22.0,44.0)};
    row().w_full().justify_between()
        .child(metric("Displayed",Some(accent()),format!("{:.0}",p.displayed),"FPS",size))
        .child(metric("Rendered",Some(second()),format!("{:.0}",p.rendered),"FPS",size))
        .child(metric("Latency",None,p.latency.map_or_else(||"-".to_owned(),|ms|format!("{ms:.1}")),if p.latency.is_some() {"ms"} else {""},size))
}

fn axis_time(value:u64,span:u64) -> String {
    if span>=240 && span%240==0 {format!("{}m",value/60)} else if span>=60 {format!("{}:{:02}",value/60,value%60)} else {format!("{value}s")}
}

fn step(s:&mut UiState,e:&KeyEvent,_:&mut Tx) -> bool {
    let Some(run)=s.selected_game().and_then(|g|s.sessions.runs.get(&g.id)) else {return false};
    let Some(last)=run.readings.len().checked_sub(1) else {return false};
    let cursor=s.sessions.cursor.unwrap_or(last/2).min(last);
    s.sessions.cursor=match e.key {
        Key::Left=>Some(cursor.saturating_sub(1)), Key::Right=>Some((cursor+1).min(last)),
        Key::Home=>Some(0), Key::End=>Some(last), Key::Escape=>None,
        _=>return false,
    };
    true
}

fn trace(path:&mut Vec<[f32;2]>, progress:f32) {
    if progress>=1.0 {return;}
    let length=|p:&[[f32;2]]| (p[1][0]-p[0][0]).hypot(p[1][1]-p[0][1]);
    let mut left=progress*path.windows(2).map(length).sum::<f32>();
    for i in 1..path.len() {
        let d=length(&path[i-1..=i]);
        if d>left {
            let [x,y]=path[i-1];
            path[i]=[x+(path[i][0]-x)*left/d,y+(path[i][1]-y)*left/d];
            path.truncate(i+1);
            break;
        }
        left-=d;
    }
}

fn chart(state:&UiState,run:&Run,diagnostics:bool,width:f32,height:f32) -> El {
    let cursor=state.sessions.cursor;
    let Some(first)=run.readings.first() else {return el()};
    let span=run.duration().max(1);
    let w=(width-36.0).max(10.0);
    let h=(height-30.0).max(40.0);
    let peak=run.readings.iter().map(|p|p.displayed.max(p.rendered)).fold(0.0,f32::max);
    let ceiling=if run.example {240.0} else {((peak*1.05/40.0).ceil()*40.0).max(40.0)};
    let x=|p:&Reading|w*p.time.saturating_sub(first.time) as f32/span as f32;
    let y=|v:f32|h*(1.0-v/ceiling);
    let mut shape=Shape::new().view_box(w,h);
    let mut axis=col().w(33.0).h(h+12.0).justify_between();
    let mut times=row().w(w).justify_between();
    for i in 0..=4 {
        let v=ceiling*(4-i) as f32/4.0;
        let mut start=0.0;
        while start<w {
            shape=shape.line([start,y(v)],[(start+3.0).min(w),y(v)],0.8,LineCap::Round,c("#2b313c"));
            start+=6.0;
        }
        axis=axis.child(text(format!("{v:.0}")).font(SMALL).color(dim()));
        times=times.child(text(axis_time(span*i/4,span)).font(SMALL).color(dim()));
    }
    for displayed in [true,false] {
        let color=if displayed {accent()} else {second()};
        let progress=if state.prefs.still || cursor.is_some() {1.0} else {state.reveal.trace(diagnostics,if displayed {0.0} else {0.06})};
        if progress<=0.0 {continue;}
        let mut path:Vec<_>=run.readings.iter().map(|p|[x(p),y(if displayed {p.displayed} else {p.rendered})]).collect();
        if progress>0.36 {
            let mut fill=path.clone();
            fill.extend([[w,h],[0.0,h]]);
            let alpha=0.14*(progress-0.36)/0.64;
            shape=shape.fill_gradient(fill,ShapeGradient::linear([0.0,0.0],[0.0,h],[(0.0,second().alpha(alpha)),(1.0,second().alpha(0.0))]));
        }
        trace(&mut path,progress);
        shape=shape.stroke(path,if displayed {1.8} else {1.5},color);
    }
    let mut plot=el().size(w,h).key("session-chart").role("slider").label("Inspect frame rates with Left and Right").focusable(true)
        .on_visible(move |s:&mut UiState,on:bool,_:&mut Tx|s.reveal.chart_visible[usize::from(diagnostics)]=on)
        .on_key(step).on_hover_change(|s:&mut UiState,on:bool,_:&mut Tx|if !on {s.sessions.cursor=None;})
        .on_pointer_move_local(move |s:&mut UiState,p,_| {
            let Some(r)=s.selected_game().and_then(|g|s.sessions.runs.get(&g.id)) else {return};
            let Some(start)=r.readings.first() else {return};
            let at=start.time+(p.x/w).clamp(0.0,1.0).mul_add(span as f32,0.5) as u64;
            s.sessions.cursor=r.readings.iter().enumerate().min_by_key(|(_,sample)|sample.time.abs_diff(at)).map(|(i,_)|i);
        });
    let inspected=cursor.and_then(|i|run.readings.get(i));
    if let Some(p)=inspected {
        shape=shape.line([x(p),0.0],[x(p),h],1.0,LineCap::Round,muted());
    }
    plot=plot.child(canvas(shape).size(w,h));
    if let Some(p)=inspected {
        for (rate,tint) in [(p.rendered,second()),(p.displayed,accent())] {
            plot=plot.child(el().absolute(x(p)-4.0,y(rate)-4.0).size(8.0,8.0).radius(4.0).fill(tint).border(1.0,bg()));
        }
        let time=p.time.saturating_sub(first.time);
        plot=plot.child(super::motion::fade(text(format!("{}:{:02}",time/60,time%60)).key("chart-time"),0.0,0.55,0.0).absolute((x(p)-23.0).clamp(0.0,(w-54.0).max(0.0)),0.0)
            .font(BODY_12).color(ink()).px(6.0).py(2.0).radius(4.0).fill(c("#303948")));
    }
    row().items_start().gap(3.0).w_full().child(axis).child(col().w(w).pt(6.0).gap(9.0).child(plot).child(times))
}

pub(super) fn summary(state:&UiState,record:Option<&Run>,installed:bool,diagnostics:bool,width:f32,height:f32) -> El {
    let cursor=state.sessions.cursor;
    let short=height<250.0;
    let panel=col().size(width,height).py(if short {15.0} else {19.0}).justify_between();
    let Some(run)=record else {
        return panel.pt(35.0).child(if installed {
            message("No session recorded","No session log was found. Check the game files or open live status while the game is running.",false)
        } else {
            message("Mod not installed","Set up a profile here, then review the proxy and runtime before installing. Compatibility is untested.",false)
        });
    };
    if let Some(f)=&run.failure {return panel.child(failed_run(f));}
    if run.readings.is_empty() {return panel.child(message("Session log available","The log has no recorded FPS measurements. Open diagnostics to inspect it.",false));}
    let sample=cursor.and_then(|i|run.readings.get(i)).copied().unwrap_or_else(||run.average());
    let panel=panel.child(metrics(sample,width));
    if run.readings.len()==1 {
        return panel.child(message("One status snapshot","These are the last reported values. The graph needs another measurement from this session.",false));
    }
    let reserved=if short {96.0} else if width<380.0 {110.0} else {125.0};
    panel.child(chart(state,run,diagnostics,width,(height-reserved).max(94.0)))
}
