// All Epic traffic goes through Legendary, which is embedded in this exe.
use std::{fs, io::{BufRead, BufReader, Read}, path::PathBuf, process::{Command, Stdio},
          sync::mpsc::Sender, thread};
use eframe::egui::Context;
use serde_json::Value;

const LEGENDARY: &[u8] = include_bytes!("../legendary.exe");

pub struct Game { pub id: String, pub title: String, pub cover: String, pub installed: bool }

pub enum Msg {
    Library(Vec<Game>),
    Line(String),
    Done { what: String, ok: bool, log: String },
}

pub fn data_dir() -> PathBuf {
    let d = PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_else(|_| ".".into()))
        .join("STLT Launcher");
    let _ = fs::create_dir_all(&d);
    d
}

fn command(args: &[&str]) -> Command {
    let exe = data_dir().join("legendary.exe");
    if fs::metadata(&exe).map(|m| m.len()).unwrap_or(0) != LEGENDARY.len() as u64 {
        let _ = fs::write(&exe, LEGENDARY);
    }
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
    let o = command(args).output().map_err(|e| e.to_string())?;
    serde_json::from_slice(&o.stdout)
        .map_err(|_| String::from_utf8_lossy(&o.stderr).into_owned())
}

pub fn refresh(tx: Sender<Msg>, ctx: Context) {
    thread::spawn(move || {
        let result = json(&["list", "--json"]).and_then(|all| {
            let installed: Vec<String> = json(&["list-installed", "--json"])?.iter()
                .filter_map(|g| g["app_name"].as_str().map(String::from)).collect();
            let mut games: Vec<Game> = all.iter().map(|g| {
                let id = g["app_name"].as_str().unwrap_or_default().to_string();
                let cover = g["metadata"]["keyImages"].as_array()
                    .and_then(|a| a.iter().find(|i| i["type"] == "DieselGameBoxTall"))
                    .and_then(|i| i["url"].as_str())
                    .map(|u| format!("{}?h=400&resize=1", u.replace(' ', "%20")))
                    .unwrap_or_default();
                Game { installed: installed.contains(&id), cover,
                       title: g["app_title"].as_str().unwrap_or(&id).to_string(), id }
            }).collect();
            games.sort_by_key(|g| g.title.to_lowercase());
            Ok(games)
        });
        let _ = tx.send(match result {
            Ok(g) => Msg::Library(g),
            Err(log) => Msg::Done { what: "Loading library".into(), ok: false, log },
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
        for line in BufReader::new(err).split(b'\n').map_while(Result::ok) {
            let line = String::from_utf8_lossy(&line).trim().to_string();
            if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(data_dir().join("log.txt")) {
                let _ = std::io::Write::write_all(&mut f, format!("{line}\n").as_bytes());
            }
            if line.contains("ERROR") || line.contains("CRITICAL") { log = line.clone(); }
            let _ = tx.send(Msg::Line(line));
            ctx.request_repaint();
        }
        let ok = child.wait().map(|s| s.success()).unwrap_or(false);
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
