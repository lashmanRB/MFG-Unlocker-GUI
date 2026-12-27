use std::collections::HashMap;
use std::path::Path;
use std::time::{Duration, Instant};

use rune::Tx;
use crate::{app_core, model::StatusSummary, status};
use super::state::{UiState, WorkspaceTab};

#[derive(Default)]
pub(super) struct History {
    pub rescan: bool,
    pub runs: HashMap<String, Run>,
    pub cursor: Option<usize>,
    selected: Option<String>,
    busy: bool,
    next: Option<Instant>,
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Reading {
    pub time: u64,
    pub rendered: f32,
    pub displayed: f32,
    pub latency: Option<f32>,
}

#[derive(Default)]
pub(super) struct Run {
    pub requested: Option<String>,
    pub graphics: Option<String>,
    pub readings: Vec<Reading>,
    pub failure: Option<Failure>,
    pub example: bool,
    pub log: Option<String>,
    pub modified: u64,
    pub elapsed: Option<u64>,
    folder: String,
    pid: u32,
}

#[derive(Clone, Debug)]
pub(super) struct Failure {
    pub title: &'static str,
    pub reason: &'static str,
    pub code: String,
    pub stages: Vec<(String, String)>,
    pub excerpt: String,
}

impl History {
    pub fn failure(&self, id: &str) -> Option<&Failure> {
        self.runs.get(id)?.failure.as_ref()
    }
}

impl Run {
    pub fn example() -> Self {
        let heights=[52,45,48,34,29,30,37,43,33,36,32,28,30,25,30,37,38,41,35,43,45,44,37,32,29,33,26,25,28,21,26,28,36,33,32,26,30,29,33,41,43,41,46,66,48,53,46,41,34,33,28,31,30,35,34,27,29,23,29,28,34,35,39,30,38,34,45,41,39,34,30,35,26,24,31,28,32,39,36,40,44,39,34,30,33,25,23,26,24,28,33,30,37,34,36,41,33,35];
        let mean=heights.iter().sum::<i32>() as f32/heights.len() as f32;
        let readings=heights.iter().enumerate().map(|(i,h)| {
            let displayed=186.0+(mean-*h as f32)*1.5;
            Reading {time:(2400*i/(heights.len()-1)) as u64,rendered:displayed/3.0,displayed,latency:Some(24.6)}
        }).collect();
        Self {example:true,readings,requested:Some("Fixed 3x".into()),graphics:Some("DirectX 12".into()),..Self::default()}
    }

    pub fn observe(&mut self, status: &StatusSummary) {
        let time = status.heartbeat;
        if time == 0 || time.saturating_add(90)<self.modified { return; }
        if time>=self.modified && status.applied_frame_generation_on && status.dlss_fps>status.real_fps {
            self.failure=None;
        }
        if self.pid != status.pid || self.readings.last().is_some_and(|p| time.saturating_sub(p.time)>120) {
            self.readings.clear();
            self.requested=None;
            self.graphics=None;
            self.pid = status.pid;
        }
        if self.requested.is_none() {
            self.requested=if status.dynamic_mode {Some("Dynamic".into())}
                else if status.desired_multiplier>0 {Some(format!("{}x",status.desired_multiplier))} else {None};
        }
        if self.graphics.is_none() {
            self.graphics=match status.graphics_api {
                1=>Some("DirectX 12".into()), 2=>Some("Vulkan".into()),
                _ if !status.discovery_api.is_empty()=>Some(status.discovery_api.clone()), _=>None,
            };
        }
        if status.real_fps <= 0.0 || status.dlss_fps <= 0.0 { return; }
        if self.readings.last().is_some_and(|p| time <= p.time) {return;}
        self.readings.push(Reading {
            time,
            rendered: status.real_fps,
            displayed: status.dlss_fps,
            latency: (status.latency_available && status.latency_state==2 && status.latency_mean_us>0)
                .then_some(status.latency_mean_us as f32 / 1000.0),
        });
        if self.readings.len()>2400 {self.readings.remove(0);}
    }

    pub fn duration(&self) -> u64 {
        match (self.readings.first(),self.readings.last()) {
            (Some(start),Some(end)) if start.time<end.time => end.time-start.time,
            _ => self.elapsed.unwrap_or_default(),
        }
    }

    pub fn average(&self) -> Reading {
        let mut avg=Reading::default();
        let mut latency=0.0;
        let mut measured=0;
        for p in &self.readings {
            avg.rendered+=p.rendered;
            avg.displayed+=p.displayed;
            if let Some(ms)=p.latency {latency+=ms;measured+=1;}
        }
        let n=self.readings.len().max(1) as f32;
        avg.rendered/=n;
        avg.displayed/=n;
        if measured>0 {avg.latency=Some(latency/measured as f32);}
        avg
    }
}

fn timestamp(line:&str) -> Option<u64> {
    let mut parts=line.strip_prefix('[')?.get(..8)?.split(':');
    let h=parts.next()?.parse::<u64>().ok()?;
    let m=parts.next()?.parse::<u64>().ok()?;
    let s=parts.next()?.parse::<u64>().ok()?;
    (h<24 && m<60 && s<60).then_some(h*3600+m*60+s)
}

fn token<'a>(line:&'a str, field:&str) -> Option<&'a str> {
    line.split_ascii_whitespace().find_map(|s|s.strip_prefix(field)).map(|s|s.trim_end_matches([')',',']))
}

pub(super) fn analyze(log:&str) -> (Option<Failure>,Option<u64>) {
    let last=log.lines().rev().find(|line|line.contains("RTXMFG build="));
    let log=last.and_then(|start|log.rfind(start)).and_then(|pos|log.get(pos..)).unwrap_or(log);
    let elapsed=log.lines().find_map(timestamp).zip(log.lines().rev().find_map(timestamp))
        .map(|(start,end)|(end+86400-start)%86400).filter(|n|*n>0);
    let mut failure=None;
    let mut excerpt=Vec::new();
    let mut stages=Vec::new();
    let mut result=None;
    for line in log.lines() {
        if !line.contains("SCENEFEED_") && !line.contains("Streamline slInit original result=0") {continue;}
        let mut keep=true;
        if line.contains("slInit original result=0") {
            stages.push(("Graphics plug-ins started".into(),"Streamline".into()));
        } else if line.contains("bridge not created:") {
            result=token(line,"result=");
        } else if line.contains("bridge refused:") {
            let api=if line.contains("Vulkan") {"Vulkan"} else if line.contains("DirectX 11") {"DX11"} else {"Graphics"};
            let size=line.split_ascii_whitespace().find(|s|s.split_once('x').is_some_and(|(x,y)|x.parse::<u32>().is_ok() && y.parse::<u32>().is_ok())).unwrap_or("");
            stages.push((format!("{api} swap chain found"),size.into()));
            let step=token(line,"step=").unwrap_or("unknown");
            let code=result.map_or_else(||format!("step={step}"),|r|format!("step={step} / {r}"));
            let reason=if step=="usage" {"The game requested a buffer option the bridge does not support. Changing the multiplier will not change those flags."} else {"The scene feed could not create the bridge. Include the failed step and result when reporting the issue."};
            failure=Some((match api {"DX11"=>"DX11 bridge refused", "Vulkan"=>"Vulkan bridge refused",_=>"Bridge refused"},reason,code));
        } else if line.contains("swap chain: seat=") {
            stages.push(("Image source found".into(),token(line,"seat=").unwrap_or("").into()));
        } else if line.contains("not attached to the ") && line.contains("chain: game_inputs_loaded") {
            failure=Some(("Scene feed blocked","The mod detected a graphics module it did not recognize. The log does not identify that module.","game_inputs_loaded".into()));
        } else if line.contains("fact feed:") || line.contains("status frame_time") || line.contains(" fed=") {
            if token(line,"fed=").and_then(|v|v.parse::<u64>().ok()).is_some_and(|n|n>0) {
                failure=None;
                stages.clear();
                excerpt.clear();
                result=None;
            }
            keep=line.contains("fact feed:");
        } else {keep=false;}
        if keep {
            excerpt.push(line.chars().take(500).collect::<String>());
            if excerpt.len()>8 {excerpt.remove(0);}
        }
        if stages.len()>2 {stages.remove(0);}
    }
    (failure.map(|(title,reason,code)| {
        stages.push((title.into(),code.clone()));
        Failure {title,reason,code,stages,excerpt:excerpt.join("\n")}
    }),elapsed)
}

enum LogUpdate {
    Unchanged,
    Missing,
    Read { name:String, modified:u64, failure:Option<Failure>, elapsed:Option<u64> },
}

struct Snapshot {
    id:String,
    folder:String,
    status:Option<StatusSummary>,
    log:LogUpdate,
}

impl Snapshot {
    fn read(id:String,folder:String,previous:Option<(String,u64)>) -> Self {
        let root=app_core::mod_data_dir(Path::new(&folder));
        let status=status::read(&root);
        let log=match app_core::logs_in(&root).into_iter().next() {
            None => LogUpdate::Missing,
            Some(file) if previous.as_ref().is_some_and(|(name,time)| *name==file.name && *time==file.modified) => LogUpdate::Unchanged,
            Some(file) => match app_core::read_log(file.path,None) {
                Ok(content) => {
                    let (failure,elapsed)=analyze(&content);
                    LogUpdate::Read {name:file.name,modified:file.modified,failure,elapsed}
                }
                Err(_) => LogUpdate::Unchanged,
            },
        };
        Self {id,folder,status,log}
    }

    fn apply(self,history:&mut History) {
        let run=history.runs.entry(self.id).or_default();
        if run.folder!=self.folder { *run=Run{folder:self.folder,..Run::default()}; }
        match self.log {
            LogUpdate::Unchanged => (),
            LogUpdate::Missing => {
                run.log=None; run.modified=0; run.failure=None; run.elapsed=None;
            }
            LogUpdate::Read {name,modified,failure,elapsed} => {
                if run.readings.last().is_some_and(|p| p.time.saturating_add(90)<modified) || run.log.as_ref().is_some_and(|old|old!=&name) {
                    run.readings.clear();
                    run.requested=None;
                    run.graphics=None;
                }
                run.log=Some(name);
                run.modified=modified;
                run.failure=failure;
                run.elapsed=elapsed;
            }
        }
        if let Some(status)=self.status {run.observe(&status);}
    }
}

pub(super) fn poll(state:&mut UiState,tx:&mut Tx) {
    if state.fixture_mode {return;}
    let Some(handle)=state.handle.clone() else {return};
    let history=&mut state.sessions;
    if history.selected!=state.selected_id {
        history.cursor=None;
        history.selected.clone_from(&state.selected_id);
        history.next=None;
    }
    if history.busy {return;}
    let all=history.rescan;
    let now=Instant::now();
    if !all {
        if state.tab==WorkspaceTab::Diagnostics {return;}
        if let Some(next)=history.next.filter(|v|*v>now) {
            tx.wake_after(next-now);
            return;
        }
    }
    let targets:Vec<_>=state.games.iter().filter(|g|g.install.is_some() && (all || Some(&g.id)==state.selected_id.as_ref()))
        .map(|g| {
            let previous=history.runs.get(&g.id).filter(|r|!all && r.folder==g.work_dir)
                .and_then(|r|r.log.clone().map(|name|(name,r.modified)));
            (g.id.clone(),g.work_dir.clone(),previous)
        }).collect();
    history.rescan=false;
    if all {history.runs.retain(|id,run|targets.iter().any(|(key,folder,_)|key==id && folder==&run.folder));}
    if targets.is_empty() {return;}
    history.next=Some(now+Duration::from_secs(2));
    history.busy=true;
    let task=rune::task::spawn("Read last sessions",move || {
        let results:Vec<_>=targets.into_iter().map(|(id,folder,previous)|Snapshot::read(id,folder,previous)).collect();
        handle.update(move |s:&mut UiState,tx:&mut Tx| {
            s.sessions.busy=false;
            if !s.sessions.rescan {
                for result in results {result.apply(&mut s.sessions);}
            }
            tx.wake_after(Duration::from_secs(2));
        });
    });
    if task.is_err() {history.busy=false;history.rescan=all;tx.wake_after(Duration::from_secs(2));}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_observed_heartbeats_count_and_pid_changes_reset_the_series() {
        let mut status=super::super::fixtures::sample_status();
        let mut run=Run::default();
        run.observe(&status);
        run.observe(&status);
        assert_eq!(run.readings.len(),1);
        status.heartbeat+=30;
        status.real_fps=100.0;
        run.observe(&status);
        assert_eq!(run.duration(),30);
        assert!((run.average().rendered-93.2).abs()<0.01);
        status.pid+=1;
        status.latency_state=1;
        run.observe(&status);
        assert_eq!(run.readings.len(),1);
        assert!(run.average().latency.is_none());
    }

    #[test]
    fn refuses_buffer_usage_and_accounts_for_midnight() {
        let (failure,elapsed)=analyze("[23:59:54.001] SCENEFEED_LIVE bridge not created: step=usage result=0x80070057\n[23:59:55.001] SCENEFEED_LIVE DirectX 11 bridge refused: seat=dlssg 2560x1440 step=usage\n[00:00:07.003] SCENEFEED_REPORT fact feed: frames=0 fed=0");
        assert_eq!(elapsed,Some(13));
        assert_eq!(failure.map(|f|f.code).as_deref(),Some("step=usage / 0x80070057"));
    }

    #[test]
    fn recovery_or_later_launch_clears_a_failed_attempt() {
        let line="SCENEFEED_LIVE not attached to the dlssg chain: game_inputs_loaded";
        assert!(analyze(line).0.is_some());
        assert!(analyze(&format!("{line}\nSCENEFEED_REPORT fact feed: frames=123 fed=122")).0.is_none());
        assert!(analyze(&format!("{line}\nRTXMFG build=1.8.2")).0.is_none());
        assert!(analyze("SCENEFEED_REPORT fact feed: frames=0 fed=0").0.is_none());
    }
}
