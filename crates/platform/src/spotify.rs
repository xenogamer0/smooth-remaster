//! Optional `spotify_cli.exe` integration for liked status and device volume.
use crate::Post;
use smooth_core::spotify::{active_device_volume, library_contains, now_playing_uri};
use std::io::Read;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use windows::core::PWSTR;
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS};
use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows::Win32::System::Threading::{GetCurrentProcessId, OpenProcess, QueryFullProcessImageNameW, CREATE_NO_WINDOW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};

const TIMEOUT: Duration = Duration::from_secs(10);
const DEBOUNCE: Duration = Duration::from_millis(120);
const CLI_CACHE_TTL: Duration = Duration::from_secs(5);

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
    /// The same song, but somebody may have liked it or turned the volume in Spotify itself. It does not say so.
    Look,
    Like(bool),
    Volume(f32),
}

fn windows_apps_dir() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|b| PathBuf::from(b).join(r"Microsoft\WindowsApps"))
}

fn appdata_spotify_dir() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|b| PathBuf::from(b).join("Spotify"))
}

/// Find the running `Spotify.exe` in the current Windows session.
fn running_spotify_exe() -> Option<PathBuf> {
    let mut my_session = 0u32;
    unsafe {
        let _ = ProcessIdToSessionId(GetCurrentProcessId(), &mut my_session);
    }
    let mut buf = [0u16; 1024];
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).ok()?;
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(snap, &mut e).is_ok();
        let mut found = None;
        while more {
            let name_len = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
            let name = String::from_utf16_lossy(&e.szExeFile[..name_len]);
            if name.eq_ignore_ascii_case("Spotify.exe") {
                let mut sess = 0u32;
                if ProcessIdToSessionId(e.th32ProcessID, &mut sess).is_ok() && sess == my_session {
                    if let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, e.th32ProcessID) {
                        let mut len = buf.len() as u32;
                        if QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).is_ok() {
                            found = Some(PathBuf::from(String::from_utf16_lossy(&buf[..len as usize])));
                        }
                        let _ = CloseHandle(p);
                        if found.is_some() {
                            break;
                        }
                    }
                }
            }
            more = Process32NextW(snap, &mut e).is_ok();
        }
        let _ = CloseHandle(snap);
        found
    }
}

fn resolve_cli_path() -> Option<PathBuf> {
    if let Some(exe) = running_spotify_exe() {
        let s = exe.to_string_lossy();
        let dir = if s.to_ascii_lowercase().contains("\\windowsapps\\") { windows_apps_dir() } else { exe.parent().map(Path::to_path_buf) };
        if let Some(p) = dir.map(|d| d.join("spotify_cli.exe")).filter(|p| p.is_file()) {
            return Some(p);
        }
    }
    if let Some(p) = appdata_spotify_dir().map(|d| d.join("spotify_cli.exe")).filter(|p| p.is_file()) {
        return Some(p);
    }
    windows_apps_dir().map(|d| d.join("spotify_cli.exe")).filter(|p| p.is_file())
}

pub fn cli_path() -> Option<PathBuf> {
    /// When it was looked for, and what was found.
    type Looked = Option<(Instant, Option<PathBuf>)>;
    static CACHE: OnceLock<Mutex<Looked>> = OnceLock::new();
    let lock = CACHE.get_or_init(|| Mutex::new(None));
    if let Ok(guard) = lock.lock() {
        if let Some((at, path)) = guard.as_ref() {
            if at.elapsed() < CLI_CACHE_TTL {
                return path.clone();
            }
        }
    }
    let resolved = resolve_cli_path();
    if let Ok(mut guard) = lock.lock() {
        *guard = Some((Instant::now(), resolved.clone()));
    }
    resolved
}

/// Target for the "Open Spotify" button: discovered `Spotify.exe` or `spotify:` URI.
pub fn open_target() -> String {
    let exe = cli_path()
        .and_then(|p| p.parent().map(|d| d.join("Spotify.exe")))
        .filter(|p| p.is_file())
        .or_else(|| appdata_spotify_dir().map(|d| d.join("Spotify.exe")).filter(|p| p.is_file()))
        .or_else(|| windows_apps_dir().map(|d| d.join("Spotify.exe")).filter(|p| p.is_file()));
    exe.map_or_else(|| "spotify:".into(), |p| p.to_string_lossy().into_owned())
}

fn run(exe: &Path, args: &[&str]) -> Option<String> {
    let mut child = Command::new(exe).args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(CREATE_NO_WINDOW.0).spawn().ok()?;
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
    let uri = run(exe, &["now-playing", "--format", "json"]).and_then(|s| now_playing_uri(&s));
    let liked = uri.as_deref().and_then(|u| run(exe, &["library", "contains", u, "--format", "json"])).and_then(|s| library_contains(&s));
    let volume = match run(exe, &["devices", "list", "--format", "json"]) {
        Some(s) => active_device_volume(&s),
        None => prev.volume,
    };
    Info { has_cli: true, uri, liked, volume }
}

pub fn start(post: Post<Info>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    crate::util::thread("spotify", move || {
        let mut state = Info { has_cli: cli_path().is_some(), ..Default::default() };
        post(state.clone());
        let mut pending_vol: Option<f32> = None;
        loop {
            let cmd = match pending_vol {
                Some(v) => match rx.recv_timeout(DEBOUNCE) {
                    Ok(c) => c,
                    Err(RecvTimeoutError::Timeout) => {
                        pending_vol = None;
                        if let Some(exe) = cli_path() {
                            let arg = format!("{:.2}", v.clamp(0.0, 1.0));
                            let _ = run(&exe, &["volume", &arg]);
                            state.has_cli = true;
                            state.volume = match run(&exe, &["devices", "list", "--format", "json"]) {
                                Some(s) => active_device_volume(&s),
                                None => state.volume,
                            };
                        } else {
                            state = Info::default();
                        }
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
            let Some(exe) = cli_path() else {
                pending_vol = None;
                state = Info::default();
                post(state.clone());
                continue;
            };
            state.has_cli = true;
            match cmd {
                Cmd::Volume(v) => {
                    pending_vol = Some(v);
                }
                Cmd::Refresh => {
                    state = query_all(&exe, &state);
                    post(state.clone());
                }
                Cmd::Look => {
                    let liked = state.uri.as_deref().and_then(|u| run(&exe, &["library", "contains", u, "--format", "json"])).and_then(|s| library_contains(&s));
                    let volume = run(&exe, &["devices", "list", "--format", "json"]).map_or(state.volume, |s| active_device_volume(&s));
                    state = Info { liked: liked.or(state.liked), volume, ..state };
                    post(state.clone());
                }
                Cmd::Like(want) => {
                    let uri = state.uri.clone().or_else(|| run(&exe, &["now-playing", "--format", "json"]).and_then(|s| now_playing_uri(&s)));
                    if let Some(u) = uri {
                        state.uri = Some(u.clone());
                        let sub = if want { "add" } else { "remove" };
                        let _ = run(&exe, &["library", sub, &u]);
                        state.liked = run(&exe, &["library", "contains", &u, "--format", "json"]).and_then(|s| library_contains(&s));
                    }
                    post(state.clone());
                }
            }
        }
    });
    tx
}
