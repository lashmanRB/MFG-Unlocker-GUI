use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use rune::{Image, ImageCache, Pixels, Tx};
use super::state::UiState;

pub struct Banner {
    pub hero: Option<Image>,
    pub logo: Option<(Pixels, f32)>,
}

pub fn folder(state:&UiState,id:u32) -> Option<PathBuf> {
    let steam=state.scan.as_ref()?.scan.steam_path.as_ref()?;
    Some(Path::new(steam).join("appcache").join("librarycache").join(id.to_string()))
}

fn bounded(reader:impl Read) -> Option<Vec<u8>> {
    const LIMIT:u64=8*1024*1024;
    let mut buffer=Vec::new();
    reader.take(LIMIT+1).read_to_end(&mut buffer).ok()?;
    (!buffer.is_empty() && buffer.len()<=usize::try_from(LIMIT).ok()?).then_some(buffer)
}

fn local(path:&Path) -> Option<Vec<u8>> {
    let meta=path.symlink_metadata().ok()?;
    if !meta.is_file() || meta.is_symlink() {return None;}
    bounded(fs::File::open(path).ok()?)
}

fn hash(name:&str) -> bool {
    name.len()==40 && name.bytes().all(|c|c.is_ascii_hexdigit())
}

pub fn icon(root:&Path) -> Option<Vec<u8>> {
    let entries=fs::read_dir(root).ok()?;
    for entry in entries.flatten() {
        let path=entry.path();
        if path.extension().is_some_and(|ext|ext=="jpg") && path.file_stem().and_then(|s|s.to_str()).is_some_and(hash) {
            if let Some(data)=local(&path) {return Some(data);}
        }
    }
    local(&root.join("library_600x900.jpg"))
}

fn find(root:&Path,name:&str) -> Option<Vec<u8>> {
    if let Some(data)=local(&root.join(name)) {return Some(data);}
    let recent=fs::read_dir(root).ok()?.flatten()
        .filter(|e|e.file_type().is_ok_and(|t|t.is_dir()) && e.file_name().to_str().is_some_and(hash))
        .map(|e|e.path().join(name)).filter(|p|p.is_file())
        .max_by_key(|p|p.metadata().and_then(|m|m.modified()).ok())?;
    local(&recent)
}

fn trim_logo(bytes:&[u8]) -> Option<(Pixels,f32)> {
    let image=rune::image::png_rgba8_with_limits(bytes,rune::ImageLimits::default()).ok()?;
    let (w,h)=image.dimensions();
    let (mut left,mut top,mut right,mut bottom)=(w,h,0,0);
    let (mut solid,mut light)=(0u64,0u64);
    for (i,p) in image.as_raw().chunks_exact(4).enumerate() {
        let &[r,g,b,a]=p else {return None};
        if a<32 {continue;}
        let i=u32::try_from(i).ok()?;
        let (x,y)=(i%w,i/w);
        left=left.min(x); right=right.max(x+1); top=top.min(y); bottom=bottom.max(y+1);
        if a>120 {
            solid+=1;
            if u32::from(r)*213+u32::from(g)*715+u32::from(b)*72>110_000 {light+=1;}
        }
    }
    if right<=left || bottom<=top {return None;}
    let (width,height)=(right-left,bottom-top);
    let mut data=Vec::with_capacity((width*height*4) as usize);
    for y in top..bottom {
        data.extend_from_slice(image.as_raw().get(((y*w+left)*4) as usize..((y*w+right)*4) as usize)?);
    }
    let dark=light*100<solid*12;
    for p in data.chunks_exact_mut(4) {
        for channel in p.iter_mut().take(3) {
            *channel=if dark {255} else {u8::try_from(u16::from(*channel)*112/100).unwrap_or(255)};
        }
    }
    let ratio=f32::from(u16::try_from(width).ok()?)/f32::from(u16::try_from(height).ok()?);
    Some((Pixels::from_rgba(width,height,data),ratio))
}

pub fn load(root:Option<&Path>,id:u32,network:bool) -> Banner {
    let read=|name:&str| {
        if let Some(data)=root.and_then(|d|find(d,name)) {return Some(data);}
        if !network {return None;}
        let response=reqwest::blocking::Client::builder().timeout(Duration::from_secs(6)).build().ok()?
            .get(format!("https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/{id}/{name}"))
            .send().ok()?.error_for_status().ok()?;
        bounded(response)
    };
    let cache=ImageCache::new(Arc::new(||{}));
    let hero=read("library_hero.jpg").map(|bytes|cache.load_scaled(bytes,1920.0,1.0));
    let logo=read("logo.png").as_deref().and_then(trim_logo);
    Banner {hero:hero.filter(|image|image.wait().is_ok()),logo}
}

pub fn current(state:&UiState,id:Option<u32>) -> Option<&Banner> {
    let id=id?;
    state.banners.iter().find(|(key,_)|*key==id).map(|(_,art)|art)
}

pub fn request(state:&mut UiState) {
    if state.fixture_mode || state.art_request.is_some() {return;}
    let Some(id)=state.selected_game().and_then(|game|game.app_id) else {return};
    if current(state,Some(id)).is_some() {return;}
    let Some(handle)=state.handle.clone() else {return};
    state.art_request=Some(id);
    let root=folder(state,id);
    let task=rune::task::spawn("Steam artwork",move || {
        let banner=load(root.as_deref(),id,true);
        handle.update(move |s:&mut UiState,tx:&mut Tx| {
            tx.animated();
            s.art_request=None;
            s.banners.push_front((id,banner));
            s.banners.truncate(5);
        });
    });
    if task.is_err() { state.art_request=None; }
}
