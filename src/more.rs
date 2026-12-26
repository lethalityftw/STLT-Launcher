// Saved accounts and the launcher update check.
use std::{fs, path::PathBuf};

/// The folder Legendary itself uses.
fn config_dir() -> PathBuf {
    let var = |k: &str| std::env::var_os(k).map(PathBuf::from);
    var("LEGENDARY_CONFIG_PATH").or_else(|| var("XDG_CONFIG_HOME").map(|p| p.join("legendary")))
        .unwrap_or_else(|| var("USERPROFILE").unwrap_or_default().join(".config").join("legendary"))
}

/// (name, id) of the login stored in a user.json style file.
fn who(file: &PathBuf) -> Option<(String, String)> {
    let v: serde_json::Value = serde_json::from_slice(&fs::read(file).ok()?).ok()?;
    let id: String = v["account_id"].as_str()?.chars().filter(char::is_ascii_alphanumeric).collect();
    Some((v["displayName"].as_str().unwrap_or("Account").to_string(), id))
}

pub fn current() -> Option<(String, String)> { who(&config_dir().join("user.json")) }

/// Saved accounts other than the signed-in one. They stay beside Legendary's own login file.
pub fn saved() -> Vec<(String, String)> {
    let now = current().map(|c| c.1);
    fs::read_dir(config_dir().join("accounts")).into_iter().flatten().flatten()
        .filter_map(|e| who(&e.path())).filter(|a| Some(&a.1) != now.as_ref()).collect()
}

/// Puts the current login aside (if any) and brings in `next`. None leaves you signed out.
pub fn switch(next: Option<&str>) -> std::io::Result<()> {
    let (dir, user) = (config_dir().join("accounts"), config_dir().join("user.json"));
    let target = next.map(|id| dir.join(format!("{id}.json")));
    if let Some(t) = &target { if !t.is_file() { return Err(std::io::ErrorKind::NotFound.into()); } }
    fs::create_dir_all(&dir)?;
    if let Some((_, id)) = current() {
        fs::copy(&user, dir.join(format!("{id}.json")))?;
        fs::remove_file(&user)?;
    }
    if let Some(t) = target { fs::copy(t, user)?; }
    Ok(())
}

/// Removes the saved copy of the signed-in account, used when signing out.
pub fn forget_current() {
    if let Some((_, id)) = current() { let _ = fs::remove_file(config_dir().join("accounts").join(format!("{id}.json"))); }
}

pub const BUILD: Option<&str> = option_env!("STLT_BUILD");
pub const RELEASES: &str = "https://github.com/lethalityftw/STLT-Launcher/releases/latest";

/// Asks GitHub only when the button is pressed. No token is ever built into the app.
pub fn check_update() -> String {
    let answer = ureq::get("https://api.github.com/repos/lethalityftw/STLT-Launcher/releases/latest")
        .set("User-Agent", "STLT-Launcher").timeout(std::time::Duration::from_secs(15)).call();
    let text = match answer.map(|r| r.into_string()) {
        Ok(Ok(t)) => t,
        Err(ureq::Error::Status(404, _)) => return "No public release found (a private repo cannot be checked).".into(),
        _ => return "Could not reach GitHub.".into(),
    };
    let v: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
    let latest = v["tag_name"].as_str().and_then(|t| t.strip_prefix("build-")).and_then(|n| n.parse::<u64>().ok());
    match (latest, BUILD.and_then(|b| b.parse::<u64>().ok())) {
        (Some(l), Some(b)) if l > b => format!("Update available: build {l}."),
        (Some(l), Some(_)) => format!("You are up to date (build {l})."),
        _ => "Could not compare versions.".into(),
    }
}
