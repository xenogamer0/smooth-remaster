//! Optional `spotify_cli.exe` integration for liked status and device volume.
use crate::Post;
use smooth_core::spotify::{active_device_volume, library_contains, now_playing_uri};
use std::io::Read;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};
use windows::Win32::System::Threading::CREATE_NO_WINDOW;

const TIMEOUT: Duration = Duration::from_secs(10);
const DEBOUNCE: Duration = Duration::from_millis(120);

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Info {
    pub has_cli: bool,
    pub uri: Option<String>,
    pub liked: Option<bool>,
    pub volume: Option<f32>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    Refresh,
    Like(bool),
    Volume(f32),
}

pub fn cli_path() -> Option<PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA")?;
    let p = PathBuf::from(base).join(r"Microsoft\WindowsApps\spotify_cli.exe");
    p.is_file().then_some(p)
}

fn run(exe: &Path, args: &[&str]) -> Option<String> {
    let mut child = Command::new(exe)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW.0)
        .spawn()
        .ok()?;
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                if !status.success() {
                    return None;
                }
                let mut out = String::new();
                if let Some(mut stdout) = child.stdout.take() {
                    let _ = stdout.read_to_string(&mut out);
                }
                return Some(out);
            }
            Ok(None) => {
                if start.elapsed() >= TIMEOUT {
                    let _ = child.kill();
                    let _ = child.wait();
                    return None;
                }
                std::thread::sleep(Duration::from_millis(25));
            }
            Err(_) => return None,
        }
    }
}

fn query_all(exe: &Path, prev: &Info) -> Info {
    let uri = run(exe, &["now-playing"]).and_then(|s| now_playing_uri(&s));
    let liked = uri.as_deref().and_then(|u| run(exe, &["library", "contains", u])).and_then(|s| library_contains(&s));
    let volume = run(exe, &["devices", "list"]).and_then(|s| active_device_volume(&s)).or(prev.volume);
    Info { has_cli: true, uri, liked, volume }
}

pub fn start(post: Post<Info>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    crate::util::thread("spotify", move || {
        let Some(exe) = cli_path() else {
            post(Info::default());
            while rx.recv().is_ok() {}
            return;
        };
        let mut state = Info { has_cli: true, ..Default::default() };
        post(state.clone());
        let mut pending_vol: Option<f32> = None;
        loop {
            let cmd = match pending_vol {
                Some(v) => match rx.recv_timeout(DEBOUNCE) {
                    Ok(c) => c,
                    Err(RecvTimeoutError::Timeout) => {
                        pending_vol = None;
                        let arg = format!("{:.2}", v.clamp(0.0, 1.0));
                        let _ = run(&exe, &["volume", &arg]);
                        state.volume = run(&exe, &["devices", "list"]).and_then(|s| active_device_volume(&s)).or(state.volume);
                        post(state.clone());
                        continue;
                    }
                    Err(RecvTimeoutError::Disconnected) => break,
                },
                None => match rx.recv() {
                    Ok(c) => c,
                    Err(_) => break,
                },
            };
            match cmd {
                Cmd::Volume(v) => {
                    pending_vol = Some(v);
                }
                Cmd::Refresh => {
                    state = query_all(&exe, &state);
                    post(state.clone());
                }
                Cmd::Like(want) => {
                    let uri = state.uri.clone().or_else(|| run(&exe, &["now-playing"]).and_then(|s| now_playing_uri(&s)));
                    if let Some(u) = uri {
                        state.uri = Some(u.clone());
                        let sub = if want { "add" } else { "remove" };
                        let _ = run(&exe, &["library", sub, &u]);
                        state.liked = run(&exe, &["library", "contains", &u]).and_then(|s| library_contains(&s));
                    }
                    post(state.clone());
                }
            }
        }
    });
    tx
}
