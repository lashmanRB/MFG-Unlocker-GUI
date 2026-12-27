use sha2::{Digest, Sha256};
use std::{env, fs, io::Read, path::PathBuf, time::Duration};

const SOURCE: &str = "https://raw.githubusercontent.com/google/fonts/38f49ace70adb7c6cfa5953562eba3fd59a01cb7/ofl/onest";

fn asset(name: &str, hash: &str) -> Result<(), Box<dyn std::error::Error>> {
    let path = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join(name);
    let valid = |bytes: &[u8]| format!("{:x}", Sha256::digest(bytes)) == hash;
    if fs::read(&path).is_ok_and(|bytes| valid(&bytes)) {
        return Ok(());
    }
    let bytes = if let Some(dir) = env::var_os("ONEST_FONT_DIR") {
        fs::read(PathBuf::from(dir).join(name))?
    } else {
        if env::var("CARGO_NET_OFFLINE").is_ok_and(|v| v == "true") {
            return Err("offline build".into());
        }
        let mut bytes=Vec::new();
        reqwest::blocking::Client::builder().timeout(Duration::from_secs(12)).build()?
            .get(format!("{SOURCE}/{name}")).send()?.error_for_status()?
            .take(256*1024).read_to_end(&mut bytes)?;
        bytes
    };
    if !valid(&bytes) {
        return Err(format!("unexpected checksum for {name}").into());
    }
    fs::write(path, bytes)?;
    Ok(())
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=ONEST_FONT_DIR");
    println!("cargo:rerun-if-env-changed=CARGO_NET_OFFLINE");
    println!("cargo:rustc-check-cfg=cfg(onest)");
    let font = asset("Onest[wght].ttf", "966c5c29b4755da84b6854d5c21dd4eaa2420225d0e9874de602de176d4a9f31")
        .and_then(|_| asset("OFL.txt", "071195d8806e226faeee60259c28ca67b458227af5195a73f5cfcab06e3003bc"));
    match font {
        Ok(()) => println!("cargo:rustc-cfg=onest"),
        Err(e) => println!("cargo:warning=Using Geist instead of Onest: {e}"),
    }
}
