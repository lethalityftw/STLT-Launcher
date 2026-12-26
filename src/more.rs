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

/// True when this copy was put there by the installer, so it can be replaced in place.
pub fn installed_copy() -> bool {
    std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("unins000.exe").is_file())).unwrap_or(false)
}

/// Downloads the newest installer, checks it against GitHub's SHA-256 and starts it silently.
pub fn install_update() -> Result<(), String> {
    use sha2::{Digest, Sha256};
    use std::io::Read;
    let get = |url: &str| ureq::get(url).set("User-Agent", "STLT-Launcher")
        .timeout(std::time::Duration::from_secs(180)).call().map_err(|e| e.to_string());
    let text = get("https://api.github.com/repos/lethalityftw/STLT-Launcher/releases/latest")?
        .into_string().map_err(|e| e.to_string())?;
    let v: serde_json::Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let asset = v["assets"].as_array().and_then(|a| a.iter().find(|a| a["name"] == "STLT-Launcher-Setup.exe"))
        .ok_or("The release has no installer.")?;
    let url = asset["browser_download_url"].as_str()
        .filter(|u| u.starts_with("https://github.com/lethalityftw/STLT-Launcher/releases/download/"))
        .ok_or("Unexpected download address.")?;
    let expected = asset["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).ok_or("The release has no checksum.")?;
    let mut data = Vec::new();
    get(url)?.into_reader().take(200_000_000).read_to_end(&mut data).map_err(|e| e.to_string())?;
    let actual: String = Sha256::digest(&data).iter().map(|b| format!("{b:02x}")).collect();
    if !actual.eq_ignore_ascii_case(expected) { return Err("The download did not match its checksum.".into()); }
    let file = std::env::temp_dir().join("STLT-Launcher-Update.exe");
    fs::write(&file, &data).map_err(|e| e.to_string())?;
    std::process::Command::new(file).args(["/SILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/CLOSEAPPLICATIONS"])
        .spawn().map(|_| ()).map_err(|e| e.to_string())
}
