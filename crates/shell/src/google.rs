//! Keeps the agenda in step with Google Calendar: what is added here goes there, and what is there is shown here.
use crate::jobs::{Link, Msg};
use smooth_core::date::Date;
use smooth_core::google::{self, Client, Meeting};
use smooth_core::i18n::tr;
use smooth_core::store::{write_atomic, OwnEvent};
use smooth_platform::util::{self, root_dir, thread, to_local, to_utc};
use smooth_platform::web::ask;
use std::collections::HashSet;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// The guide, in the language in use where there is one.
pub fn help() -> String {
    let page = if smooth_core::i18n::language_code() == "pt" { "google-agenda.pt-BR.md" } else { "google-calendar.md" };
    format!("https://github.com/xenogamer0/smooth-remaster/blob/main/docs/{page}")
}
const FORM: &str = "Content-Type: application/x-www-form-urlencoded\r\n";
/// How long the browser may take to come back.
const PATIENCE: Duration = Duration::from_secs(300);
/// Enough for anybody; each page has thousands of events.
const PAGES: usize = 10;

pub enum News {
    Connected,
    /// Not connected, or not any more. Says why, unless it is plain.
    Out(String),
    Synced {
        meetings: Vec<Meeting>,
        sent: Vec<OwnEvent>,
        gone: Vec<String>,
    },
    /// Still connected, but this time it did not work.
    Failed(String),
}

/// Goes up with every new attempt to connect, which ends the one before.
static TURN: AtomicU64 = AtomicU64::new(0);
/// What opens the calendar for an hour, and until when.
static ACCESS: Mutex<Option<(String, Instant)>> = Mutex::new(None);

/// The lasting key, which only this user of Windows can read.
fn key_file() -> PathBuf {
    root_dir().join("google.bin")
}
pub fn connected() -> bool {
    key_file().exists()
}
/// Only our key is thrown away. Asking Google to cancel it would also cut off everything else that uses the same project.
pub fn forget() {
    TURN.fetch_add(1, SeqCst);
    *ACCESS.lock().unwrap() = None;
    let _ = std::fs::remove_file(key_file());
}
/// What is said when the calendar is not switched on in the project of the key.
pub const OFF: &str = "Turn on the Google Calendar API in your Google project";
/// Where it is switched on: in the project of the key, if there is one already.
pub fn switch_on() -> String {
    let project = client().and_then(|c| c.id.split('-').next().filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())).map(|n| format!("?project={n}")));
    format!("https://console.cloud.google.com/apis/library/calendar-json.googleapis.com{}", project.unwrap_or_default())
}
/// What Google knows the program by. Everybody makes one of their own; none comes with the program.
fn own_key() -> PathBuf {
    root_dir().join("google.json")
}
fn client() -> Option<Client> {
    Client::read(&std::fs::read_to_string(own_key()).ok()?)
}
pub fn has_key() -> bool {
    client().is_some()
}
/// Takes the newest key among the downloads.
pub fn take_key() -> bool {
    let Some(dir) = util::downloads().and_then(|d| std::fs::read_dir(d).ok()) else { return false };
    let named = |p: &PathBuf| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("client_secret") && n.to_string_lossy().ends_with(".json"));
    let mut found: Vec<_> = dir.flatten().map(|e| e.path()).filter(named).filter_map(|p| Some((p.metadata().ok()?.modified().ok()?, p))).collect();
    found.sort();
    let text = found.into_iter().rev().filter_map(|(_, p)| std::fs::read_to_string(p).ok()).find(|t| Client::read(t).is_some());
    text.is_some_and(|t| write_atomic(&own_key(), t.as_bytes()).is_ok())
}
/// Forgets the key and what was opened with it.
pub fn forget_key() {
    forget();
    let _ = std::fs::remove_file(own_key());
}
fn keep(token: String, seconds: u64) {
    *ACCESS.lock().unwrap() = Some((token, Instant::now() + Duration::from_secs(seconds.saturating_sub(120))));
}

/// Asks the user in the browser. `false` if there is no program Google knows.
pub fn connect(link: &Link) -> bool {
    let Some(c) = client() else { return false };
    let (link, turn) = (link.clone(), TURN.fetch_add(1, SeqCst) + 1);
    thread("google login", move || {
        let news = match login(&c, turn) {
            Ok(()) => News::Connected,
            Err(why) => News::Out(why),
        };
        if TURN.load(SeqCst) == turn {
            link.send(Msg::Google(news));
        }
    });
    true
}
fn login(c: &Client, turn: u64) -> Result<(), String> {
    let failed = || tr("Google cannot be reached").to_string();
    let secret = || util::random().map(|b| google::base64(&b)).ok_or_else(failed);
    let (state, word) = (secret()?, secret()?);
    let challenge = google::base64(&util::sha256_raw(word.as_bytes()).ok_or_else(failed)?);
    // Only this PC can reach it.
    let door = TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    door.set_nonblocking(true).map_err(|e| e.to_string())?;
    let back = format!("http://127.0.0.1:{}", door.local_addr().map_err(|e| e.to_string())?.port());
    util::open(&google::login_url(c, &back, &state, &challenge));
    let until = Instant::now() + PATIENCE;
    while Instant::now() < until && TURN.load(SeqCst) == turn {
        let Ok((mut s, _)) = door.accept() else {
            std::thread::sleep(Duration::from_millis(150));
            continue;
        };
        let Some(answer) = google::answer(&hear(&mut s), &state) else {
            say(&mut s, "404 Not Found", "");
            continue;
        };
        let done = answer.map_err(|()| tr("Access was not given").to_string()).and_then(|code| {
            let (_, text) = ask("POST", google::TOKEN, FORM, &google::trade_code(c, &back, &code, &word)).map_err(|_| failed())?;
            let (access, seconds, refresh) = google::tokens(&text).ok_or_else(|| tr("Access was not given").to_string())?;
            let shut = util::vault(refresh.unwrap_or_default().as_bytes(), false).ok_or_else(failed)?;
            write_atomic(&key_file(), &shut).map_err(|e| e.to_string())?;
            keep(access, seconds);
            Ok(())
        });
        say(&mut s, "200 OK", done.as_ref().map_or_else(|e| e.as_str(), |()| tr("All set. You can close this page.")));
        return done;
    }
    Err(String::new())
}
/// The first lines of what a browser asks.
fn hear(s: &mut TcpStream) -> String {
    let _ = s.set_nonblocking(false);
    let _ = s.set_read_timeout(Some(Duration::from_secs(2)));
    let (mut all, mut b) = (vec![], [0u8; 2048]);
    while all.len() < 16384 && !all.windows(4).any(|w| w == b"\r\n\r\n") {
        match s.read(&mut b) {
            Ok(n) if n > 0 => all.extend_from_slice(&b[..n]),
            _ => break,
        }
    }
    String::from_utf8_lossy(&all).into_owned()
}
fn say(s: &mut TcpStream, status: &str, words: &str) {
    let words = words.replace('&', "&amp;").replace('<', "&lt;");
    let page = format!("<!doctype html><meta charset=utf-8><title>{}</title><body style=\"font:20px system-ui;text-align:center;margin-top:30vh\">{words}", smooth_core::APP);
    let _ = write!(s, "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{page}", page.len());
}

/// Sends what is new here, deletes what is no longer wanted, and brings everything back.
pub fn sync(link: &Link, own: Vec<OwnEvent>, gone: Vec<String>) {
    let link = link.clone();
    thread("google", move || {
        let news = exchange(own, gone).unwrap_or_else(|n| n);
        link.send(Msg::Google(news));
    });
}
fn failed() -> News {
    News::Failed(tr("Google cannot be reached").into())
}
fn again() -> News {
    News::Out(tr("Google asks you to connect again").into())
}
fn access() -> Result<String, News> {
    if let Some((t, until)) = &*ACCESS.lock().unwrap() {
        if Instant::now() < *until {
            return Ok(t.clone());
        }
    }
    let c = client().ok_or_else(|| News::Failed(tr("Google Calendar needs a google.json file").into()))?;
    let refresh = std::fs::read(key_file()).ok().and_then(|b| util::vault(&b, true)).and_then(|b| String::from_utf8(b).ok()).filter(|s| !s.is_empty()).ok_or_else(again)?;
    let (_, text) = ask("POST", google::TOKEN, FORM, &google::renew(&c, &refresh)).map_err(|_| failed())?;
    if google::refused(&text) {
        return Err(again());
    }
    let (token, seconds, _) = google::tokens(&text).ok_or_else(failed)?;
    keep(token.clone(), seconds);
    Ok(token)
}
/// What an answer other than the hoped-for one means.
fn trouble(code: u32, text: &str) -> News {
    match code {
        401 => {
            // The next time asks for a new one.
            *ACCESS.lock().unwrap() = None;
            failed()
        }
        403 if google::switched_off(text) => News::Failed(tr(OFF).into()),
        403 if text.contains("insufficient") => again(),
        _ => failed(),
    }
}
fn exchange(own: Vec<OwnEvent>, gone: Vec<String>) -> Result<News, News> {
    let head = format!("Authorization: Bearer {}\r\nContent-Type: application/json\r\n", access()?);
    let call = |method: &str, url: &str, body: &str| ask(method, url, &head, body).map_err(|_| failed());
    let mut sent = vec![];
    for e in own {
        let sum = util::sha256(format!("{}\n{}", e.start, e.title).as_bytes());
        if sum.is_empty() {
            return Err(failed());
        }
        let id = google::id(&sum);
        let body = google::body(&id, &e.title, e.start, &to_utc);
        let mut r = call("POST", &google::new_url(), &body)?;
        // It is there already, perhaps among the deleted ones.
        if r.0 == 409 {
            r = call("PUT", &google::event_url(&id), &body)?;
        }
        match r.0 {
            200..=299 => sent.push(e),
            // One it does not like stays here, and does not hold up the others.
            400 | 404 | 409 | 410 => {}
            _ => return Err(trouble(r.0, &r.1)),
        }
    }
    for id in &gone {
        let r = call("DELETE", &google::event_url(id), "")?;
        if !matches!(r.0, 200..=299 | 404 | 410) {
            return Err(trouble(r.0, &r.1));
        }
    }
    let mut ids = vec![];
    let mut next = None;
    for _ in 0..PAGES {
        let (code, text) = call("GET", &google::calendars_url(next.as_deref()), "")?;
        let (more, page) = (code == 200).then_some(&text).and_then(|t| google::calendars(t)).ok_or_else(|| trouble(code, &text))?;
        ids.extend(more);
        next = page;
        if next.is_none() {
            break;
        }
    }
    let today = Date::of(util::local_now());
    let (from, to) = (to_utc(today.add(-60).at(0)), to_utc(today.add(370).at(0)));
    let (mut meetings, mut seen) = (vec![], HashSet::new());
    for c in &ids {
        let mut next = None;
        for _ in 0..PAGES {
            let (code, text) = call("GET", &google::events_url(c, from, to, next.as_deref()), "")?;
            // A calendar that is gone or closed to us does not take the others with it.
            if matches!(code, 404 | 410) {
                break;
            }
            let (more, page) = (code == 200).then_some(&text).and_then(|t| google::events(t, tr("Busy"), &to_local)).ok_or_else(|| trouble(code, &text))?;
            // One that is in two calendars is shown once.
            meetings.extend(more.into_iter().filter(|m| seen.insert(m.id.clone())));
            next = page;
            if next.is_none() {
                break;
            }
        }
    }
    meetings.sort_by_key(|m| m.event.start);
    Ok(News::Synced { meetings, sent, gone })
}
