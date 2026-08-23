use anyhow::Result;
use std::{
    fs,
    path::PathBuf,
    time::{Duration, SystemTime},
};

fn path(key: &str) -> PathBuf {
    let base = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))
        .unwrap_or_else(|| PathBuf::from("/tmp"));
    base.join("barctl").join(key)
}

pub fn cached<F>(key: &str, ttl: Duration, f: F) -> Result<String>
where
    F: FnOnce() -> Result<String>,
{
    let p = path(key);
    let fresh = fs::metadata(&p)
        .and_then(|m| m.modified())
        .map(|t| SystemTime::now().duration_since(t).unwrap_or_default() < ttl)
        .unwrap_or(false);

    if fresh {
        if let Ok(v) = fs::read_to_string(&p) {
            return Ok(v);
        }
    }

    match f() {
        Ok(v) => {
            if let Some(dir) = p.parent() {
                let _ = fs::create_dir_all(dir);
            }
            let _ = fs::write(&p, &v);
            Ok(v)
        }
        Err(e) => fs::read_to_string(&p).map_err(|_| e),
    }
}
