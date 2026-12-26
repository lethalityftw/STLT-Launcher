// Cloud saves, game sizes, free games and desktop shortcuts.
use crate::backend::{command, data_dir, redact};
use serde_json::Value;
use std::{fs, path::{Path, PathBuf}, time::{SystemTime, UNIX_EPOCH}};

fn legendary(args: &[&str]) -> Result<(Vec<u8>, String), String> {
    let o = command(args).output().map_err(|e| e.to_string())?;
    let log = redact(&String::from_utf8_lossy(&o.stderr));
    let error = log.lines().rev().find(|l| l.contains("ERROR") || l.contains("CRITICAL") || l.contains("FATAL"));
    match error {
        Some(l) => Err(l.to_string()),
        None if !o.status.success() => Err(log.lines().last().unwrap_or("Legendary failed").to_string()),
        None => Ok((o.stdout, log)),
    }
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        if kind.is_dir() { copy_dir(&entry.path(), &to.join(entry.file_name()))?; }
        else if kind.is_file() { fs::copy(entry.path(), to.join(entry.file_name()))?; }
    }
    Ok(())
}

/// Backs up the local save, then syncs. Nothing is transferred unless the backup worked.
pub fn sync(id: &str) -> Result<(), String> {
    // First pass only records where the saves live; both directions are switched off.
    legendary(&["-y", "sync-saves", id, "--accept-path", "--skip-upload", "--skip-download"])?;
    let (json, _) = legendary(&["list-installed", "--json"])?;
    let all: Vec<Value> = serde_json::from_slice(&json).map_err(|e| e.to_string())?;
    let path = all.iter().find(|g| g["app_name"] == id).and_then(|g| g["save_path"].as_str())
        .filter(|p| !p.is_empty()).map(PathBuf::from).ok_or("Save folder is unknown, so nothing was synced.")?;
    if path.is_dir() && fs::read_dir(&path).map_err(|e| e.to_string())?.next().is_some() {
        let safe: String = id.chars().filter(char::is_ascii_alphanumeric).collect();
        let root = data_dir().join("backups").join(safe);
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
        copy_dir(&path, &root.join(now.to_string())).map_err(|e| format!("Backup failed: {e}"))?;
        let mut old: Vec<PathBuf> = fs::read_dir(&root).map_err(|e| e.to_string())?.flatten().map(|e| e.path()).collect();
        old.sort();
        for extra in old.iter().rev().skip(5) { let _ = fs::remove_dir_all(extra); }
    }
    legendary(&["-y", "sync-saves", id]).map(|_| ())
}

/// (download bytes, installed bytes) with every optional pack included.
pub fn size(id: &str) -> Result<(u64, u64), String> {
    let (json, _) = legendary(&["info", id, "--json"])?;
    let v: Value = serde_json::from_slice(&json).map_err(|e| e.to_string())?;
    match (v["manifest"]["download_size"].as_u64(), v["manifest"]["disk_size"].as_u64()) {
        (Some(a), Some(b)) => Ok((a, b)),
        _ => Err("Size is not available".into()),
    }
}

pub fn free_space(folder: &str) -> Option<u64> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        #[link(name = "kernel32")]
        extern "system" { fn GetDiskFreeSpaceExW(dir: *const u16, free: *mut u64, total: *mut u64, all: *mut u64) -> i32; }
        let dir = Path::new(folder).ancestors().find(|p| p.is_dir())?;
        let wide: Vec<u16> = dir.as_os_str().encode_wide().chain(Some(0)).collect();
        let mut free = 0u64;
        // SAFETY: the path is NUL terminated and the unused outputs may be null.
        let ok = unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut free, std::ptr::null_mut(), std::ptr::null_mut()) };
        return (ok != 0).then_some(free);
    }
    #[allow(unreachable_code)]
    { let _ = folder; None }
}

#[derive(Clone)]
pub struct Free { pub title: String, pub ends: String, pub url: String }

/// Asks Epic only when called, and reuses the answer for six hours.
pub fn free_games() -> Result<Vec<Free>, String> {
    let cache = data_dir().join("free.json");
    let fresh = fs::metadata(&cache).and_then(|m| m.modified()).ok()
        .and_then(|t| t.elapsed().ok()).is_some_and(|age| age.as_secs() < 6 * 3600);
    let text = if fresh { fs::read_to_string(&cache).map_err(|e| e.to_string())? } else {
        ureq::get("https://store-site-backend-static.ak.epicgames.com/freeGamesPromotions?locale=en-US")
            .timeout(std::time::Duration::from_secs(20)).call().map_err(|e| e.to_string())?
            .into_string().map_err(|e| e.to_string())?
    };
    let v: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let items = v["data"]["Catalog"]["searchStore"]["elements"].as_array().ok_or("Unexpected answer from Epic")?;
    if !fresh { let _ = fs::write(&cache, &text); }
    Ok(items.iter().filter_map(|g| {
        let offer = g["promotions"]["promotionalOffers"][0]["promotionalOffers"].as_array()?
            .iter().find(|o| o["discountSetting"]["discountPercentage"] == 0)?;
        let slug = g["catalogNs"]["mappings"][0]["pageSlug"].as_str()
            .or(g["offerMappings"][0]["pageSlug"].as_str()).or(g["productSlug"].as_str())
            .filter(|s| s.chars().all(|c| c.is_ascii_alphanumeric() || "-_/".contains(c)));
        let kind = if g["offerType"] == "BUNDLE" { "bundles" } else { "p" };
        Some(Free {
            title: g["title"].as_str()?.to_string(),
            ends: offer["endDate"].as_str()?.chars().take(10).collect(),
            url: slug.map_or("https://store.epicgames.com/en-US/free-games".into(),
                             |s| format!("https://store.epicgames.com/en-US/{kind}/{s}")),
        })
    }).collect())
}

/// Desktop shortcut that opens the launcher and starts this game.
pub fn shortcut(id: &str, title: &str) -> Result<(), String> {
    let name: String = title.chars().filter(|c| !"\\/:*?\"<>|".contains(*c)).collect();
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let (json, _) = legendary(&["list-installed", "--json"])?;
    let all: Vec<Value> = serde_json::from_slice(&json).map_err(|e| e.to_string())?;
    let icon = all.iter().find(|g| g["app_name"] == id)
        .and_then(|g| Some(Path::new(g["install_path"].as_str()?).join(g["executable"].as_str()?.trim_start_matches(['/', '\\']))))
        .filter(|p| p.is_file()).unwrap_or_else(|| exe.clone());
    // Values travel as variables, so a game title is never read as script.
    let script = "$d=[Environment]::GetFolderPath('Desktop'); $s=(New-Object -ComObject WScript.Shell).CreateShortcut((Join-Path $d ($env:STLT_NAME+'.lnk'))); $s.TargetPath=$env:STLT_EXE; $s.Arguments='--launch '+$env:STLT_ID; $s.IconLocation=$env:STLT_ICON+',0'; $s.Save()";
    let mut c = std::process::Command::new("powershell");
    c.args(["-NoProfile", "-NonInteractive", "-Command", script]).env("STLT_NAME", name).env("STLT_EXE", exe).env("STLT_ID", id).env("STLT_ICON", icon);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    match c.status() { Ok(s) if s.success() => Ok(()), _ => Err("Windows could not create the shortcut".into()) }
}
