// All Epic traffic goes through Legendary, which is embedded in this exe.
use std::{fs, io::{BufRead, BufReader, Read}, path::PathBuf, process::{Command, Stdio},
          sync::mpsc::Sender, thread};
use eframe::egui::Context;
use serde_json::Value;

const LEGENDARY: &[u8] = include_bytes!("../legendary.exe");

pub struct Game { pub id: String, pub title: String, pub cover: String, pub installed: bool, pub cloud: bool, pub dlcs: Vec<(String, String, bool)> }

pub enum Msg {
    Library(Vec<Game>),
    Size(String, Result<(u64, u64), String>),
    Free(Result<Vec<crate::extras::Free>, String>),
    Line(String),
    Done { what: String, ok: bool, log: String },
}

pub fn data_dir() -> PathBuf {
    let d = PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_else(|_| ".".into()))
        .join("STLT Launcher");
    let _ = fs::create_dir_all(&d);
    d
}

static HELPERS: std::sync::Mutex<Vec<u32>> = std::sync::Mutex::new(Vec::new());

pub fn command(args: &[&str]) -> Command {
    let exe = data_dir().join("legendary.exe");
    static EXTRACT: std::sync::Once = std::sync::Once::new();
    // Compare contents, not just size, so a swapped file is replaced at startup.
    EXTRACT.call_once(|| if fs::read(&exe).ok().as_deref() != Some(LEGENDARY) { let _ = fs::write(&exe, LEGENDARY); });
    let mut c = Command::new(exe);
    c.args(args).stdin(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // no console window
    }
    c
}

fn json(args: &[&str]) -> Result<Vec<Value>, String> {
    let child = command(args).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| e.to_string())?;
    let pid = child.id();
    if let Ok(mut h) = HELPERS.lock() { h.push(pid); }
    let o = child.wait_with_output();
    if let Ok(mut h) = HELPERS.lock() { h.retain(|p| *p != pid); }
    let o = o.map_err(|e| e.to_string())?;
    serde_json::from_slice(&o.stdout).map_err(|_| redact(&String::from_utf8_lossy(&o.stderr)))
}

/// Stops library queries still running when the launcher closes.
pub fn kill_helpers() {
    let pids = HELPERS.lock().map(|h| h.clone()).unwrap_or_default();
    for pid in pids { kill_tree(pid); }
}

/// Hides token-like strings and account lines before anything is shown or saved.
pub fn redact(text: &str) -> String {
    text.lines().filter(|l| !l.to_lowercase().contains("logged in as")).map(|l| l.split(' ')
        .map(|w| if w.len() >= 32 && w.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c)) { "[hidden]" } else { w })
        .collect::<Vec<_>>().join(" ")).collect::<Vec<_>>().join("\n")
}

/// Starts a game. Legendary exits once the game is running, so nothing of ours has to stay.
pub fn launch(id: &str, offline: bool, extra: &str, env: &str, tx: Sender<Msg>, ctx: Context) {
    let fail = |log: String| Msg::Done { what: "Launch".into(), ok: false, log };
    // Legendary starts games through cmd.exe on Windows, so shell characters are refused.
    if extra.contains(|c| "&|<>^%!()\"\r\n".contains(c)) {
        let _ = tx.send(fail("Launch options cannot contain & | < > ^ % ! ( ) or quotes.".into()));
        return;
    }
    let mut args = vec!["launch", id];
    if offline { args.push("--offline"); }
    args.extend(extra.split_whitespace());
    let path = data_dir().join("launch.log");
    let mut c = command(&args);
    for (k, v) in env.split(';').filter_map(|p| p.split_once('=')) {
        let k = k.trim();
        if !k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') { c.env(k, v.trim()); }
    }
    // A file instead of a pipe: the game can never keep a handle of ours open.
    match fs::File::create(&path) { Ok(f) => { c.stdout(Stdio::null()).stderr(f); } Err(e) => { let _ = tx.send(fail(e.to_string())); return; } }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000 | 0x0000_0200); // no window, own process group
    }
    let mut child = match c.spawn() { Ok(c) => c, Err(e) => { let _ = tx.send(fail(e.to_string())); return; } };
    thread::spawn(move || {
        let exited = child.wait().map(|s| s.success()).unwrap_or(false);
        let text = redact(&String::from_utf8_lossy(&fs::read(&path).unwrap_or_default()));
        let ok = exited && !text.contains("ERROR");
        let log = text.lines().rev().find(|l| l.contains("ERROR")).or(text.lines().last()).unwrap_or("").to_string();
        let _ = if ok { fs::remove_file(&path) } else { fs::write(&path, &text) };
        let _ = tx.send(Msg::Done { what: "Launch".into(), ok, log });
        ctx.request_repaint();
    });
}

pub fn refresh(tx: Sender<Msg>, ctx: Context) {
    thread::spawn(move || {
        // Signed out is a normal state (every new user), so Legendary is not even asked.
        if crate::more::current().is_none() {
            let _ = tx.send(Msg::Library(Vec::new()));
            ctx.request_repaint();
            return;
        }
        let result = json(&["list", "--json"]).and_then(|all| {
            let installed: Vec<String> = json(&["list-installed", "--json"])?.iter()
                .filter_map(|g| g["app_name"].as_str().map(String::from)).collect();
            let mut games: Vec<Game> = all.iter().map(|g| {
                let id = g["app_name"].as_str().unwrap_or_default().to_string();
                let cover = g["metadata"]["keyImages"].as_array()
                    .and_then(|a| a.iter().find(|i| i["type"] == "DieselGameBoxTall"))
                    .and_then(|i| i["url"].as_str())
                    .map(|u| format!("{}?h=360&w=270&resize=1", u.replace(' ', "%20")))
                    .unwrap_or_default();
                let dlcs = g["dlcs"].as_array().into_iter().flatten().filter_map(|d| {
                    let app = d["app_name"].as_str()?.to_string();
                    let have = installed.contains(&app);
                    Some((app, d["app_title"].as_str()?.to_string(), have))
                }).collect();
                Game { dlcs, installed: installed.contains(&id), cover,
                       cloud: g["metadata"]["customAttributes"]["CloudSaveFolder"]["value"].is_string(),
                       title: g["app_title"].as_str().unwrap_or(&id).to_string(), id }
            }).collect();
            games.sort_by_key(|g| g.title.to_lowercase());
            Ok(games)
        });
        let _ = tx.send(match result {
            Ok(g) => Msg::Library(g),
            Err(log) => {
                // A short message instead of Legendary's crash dump.
                let log = if log.contains("credentials") || log.contains("Login failed") || log.contains("InvalidCredentials") {
                    "Your sign-in has expired. Please sign in again.".into()
                } else {
                    log.lines().rev().find(|l| !l.starts_with("[PYI-")).unwrap_or("").to_string()
                };
                Msg::Done { what: "Loading library".into(), ok: false, log }
            }
        });
        ctx.request_repaint();
    });
}

/// Runs a Legendary command in the background and streams its log. Returns the PID.
pub fn run(what: &str, args: &[&str], input: &str, tx: Sender<Msg>, ctx: Context) -> Option<u32> {
    let what = what.to_string();
    let mut child = match command(args).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn() {
        Ok(c) => c,
        Err(e) => {
            let _ = tx.send(Msg::Done { what, ok: false, log: e.to_string() });
            return None;
        }
    };
    let pid = child.id();
    // Answers Legendary's optional-pack question; blank means required files only.
    if let Some(mut i) = child.stdin.take() {
        let _ = std::io::Write::write_all(&mut i, format!("{input}\n").as_bytes());
    }
    let err: Box<dyn Read + Send> = Box::new(child.stderr.take()?);
    thread::spawn(move || {
        let mut log = String::new();
        let (mut last, mut trace) = (String::new(), false);
        for line in BufReader::new(err).split(b'\n').map_while(Result::ok) {
            let line = String::from_utf8_lossy(&line).trim().to_string();
            // Only problems are saved, redacted, and the file is capped at about 1 MB.
            trace |= line.starts_with("Traceback");
            let wrapper = line.starts_with("[PYI-");
            if !line.is_empty() && !wrapper { last = redact(&line); }
            if trace || line.contains("ERROR") || line.contains("CRITICAL") {
                let p = data_dir().join("log.txt");
                if fs::metadata(&p).map(|m| m.len()).unwrap_or(0) > 1_000_000 { let _ = fs::remove_file(&p); }
                if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(p) {
                    let _ = std::io::Write::write_all(&mut f, format!("{}\n", redact(&line)).as_bytes());
                }
            }
            if !wrapper && (line.contains("ERROR") || line.contains("CRITICAL")) { log = redact(&line); }
            let _ = tx.send(Msg::Line(line));
            ctx.request_repaint();
        }
        let ok = child.wait().map(|s| s.success()).unwrap_or(false);
        if trace || log.is_empty() { log = last; }
        if ok && what == "Download" { crate::tray::downloaded(); }
        let _ = tx.send(Msg::Done { what, ok, log });
        ctx.request_repaint();
    });
    Some(pid)
}

/// Legendary spawns worker processes, so the whole tree has to be stopped.
pub fn kill_tree(pid: u32) {
    let mut c = Command::new("taskkill");
    c.args(["/T", "/F", "/PID", &pid.to_string()]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    let _ = c.status();
}

static QUEUE: std::sync::Mutex<std::collections::VecDeque<(PathBuf, String)>> = std::sync::Mutex::new(std::collections::VecDeque::new());

fn cover_path(g: &Game) -> PathBuf {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    g.cover.hash(&mut h);
    let id: String = g.id.chars().filter(char::is_ascii_alphanumeric).collect();
    data_dir().join("covers").join(format!("{id}-{:x}.jpg", h.finish()))
}

/// The cached cover, if it has been saved already.
pub fn cover_uri(g: &Game) -> Option<String> {
    let p = cover_path(g);
    p.exists().then(|| format!("file://{}", p.display()))
}

/// Moves a cover that is on screen to the front of the line.
pub fn want(g: &Game) {
    let p = cover_path(g);
    if let Ok(mut q) = QUEUE.lock() {
        if let Some(i) = q.iter().position(|x| x.0 == p) {
            if i > 24 { if let Some(item) = q.remove(i) { q.push_front(item); } }
        }
    }
}

/// Saves every missing cover to disk once, six at a time.
pub fn prefetch(games: &[Game], ctx: Context) {
    let _ = fs::create_dir_all(data_dir().join("covers"));
    let Ok(mut q) = QUEUE.lock() else { return };
    let idle = q.is_empty();
    *q = games.iter().filter(|g| g.cover.starts_with("https://")).map(|g| (cover_path(g), g.cover.clone()))
        .filter(|(p, _)| !p.exists()).collect();
    drop(q);
    if !idle { return; }
    for n in 0..6 {
        let ctx = ctx.clone();
        thread::spawn(move || loop {
            let Some((path, url)) = QUEUE.lock().ok().and_then(|mut q| q.pop_front()) else { break };
            let Ok(response) = ureq::get(&url).timeout(std::time::Duration::from_secs(20)).call() else { continue };
            let mut data = Vec::new();
            if response.into_reader().take(2_000_000).read_to_end(&mut data).is_err() { continue; }
            let tmp = path.with_extension(format!("tmp{n}"));
            if fs::write(&tmp, &data).is_ok() && fs::rename(&tmp, &path).is_ok() { ctx.request_repaint(); }
        });
    }
}
