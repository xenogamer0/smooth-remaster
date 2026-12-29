//! Google Calendar: what is asked of it and what its answers mean.
use crate::date::{minutes, Date, DAY};
use crate::ics::Event;
use crate::search::encode;
use crate::usage::moment;
use serde_json::{json, Value};

const LOGIN: &str = "https://accounts.google.com/o/oauth2/v2/auth";
pub const TOKEN: &str = "https://oauth2.googleapis.com/token";
const API: &str = "https://www.googleapis.com/calendar/v3/";
/// Events, and the names of the calendars. Nothing else of the account.
const SCOPES: &str = "https://www.googleapis.com/auth/calendar.events https://www.googleapis.com/auth/calendar.calendarlist.readonly";
/// The events made here have an id that starts like this. Only those can be deleted here.
const OURS: &str = "smooth";
const TITLE: usize = 300;

#[derive(Clone, Debug, PartialEq)]
pub struct Meeting {
    pub event: Event,
    pub id: String,
}
impl Meeting {
    pub fn ours(&self) -> bool {
        self.id.starts_with(OURS)
    }
}

/// The program Google knows, from the file its console offers for download.
#[derive(Clone, PartialEq)]
pub struct Client {
    pub id: String,
    pub secret: String,
}
impl Client {
    pub fn read(json: &str) -> Option<Client> {
        let v: Value = serde_json::from_str(json.trim_start_matches('\u{feff}')).ok()?;
        let v = v.get("installed").unwrap_or(&v);
        let text = |k: &str| v[k].as_str().filter(|s| !s.is_empty()).map(String::from);
        Some(Client { id: text("client_id")?, secret: text("client_secret")? })
    }
}

fn form(fields: &[(&str, &str)]) -> String {
    fields.iter().map(|(k, v)| format!("{k}={}", encode(v))).collect::<Vec<_>>().join("&")
}
/// The page where the user says yes. `challenge` is the SHA-256 of the secret word given later, in base64.
pub fn login_url(c: &Client, back: &str, state: &str, challenge: &str) -> String {
    let fields = [
        ("client_id", c.id.as_str()),
        ("redirect_uri", back),
        ("response_type", "code"),
        ("scope", SCOPES),
        ("state", state),
        ("code_challenge", challenge),
        ("code_challenge_method", "S256"),
        ("access_type", "offline"),
        ("prompt", "consent"),
    ];
    format!("{LOGIN}?{}", form(&fields))
}
pub fn trade_code(c: &Client, back: &str, code: &str, word: &str) -> String {
    form(&[("client_id", &c.id), ("client_secret", &c.secret), ("redirect_uri", back), ("code", code), ("code_verifier", word), ("grant_type", "authorization_code")])
}
pub fn renew(c: &Client, refresh: &str) -> String {
    form(&[("client_id", &c.id), ("client_secret", &c.secret), ("refresh_token", refresh), ("grant_type", "refresh_token")])
}

/// Base64 for addresses, without the padding.
pub fn base64(b: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::new();
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..=c.len() {
            out.push(LETTERS[(n >> (18 - 6 * i) & 63) as usize] as char);
        }
    }
    out
}
fn decode(s: &str) -> Option<String> {
    let (b, mut out, mut i) = (s.as_bytes(), vec![], 0);
    while i < b.len() {
        if b[i] == b'%' {
            out.push(u8::from_str_radix(std::str::from_utf8(b.get(i + 1..i + 3)?).ok()?, 16).ok()?);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// What the browser brings back: the code, or that the answer was no. `None` for anything that is not the answer to
/// our own question.
pub fn answer(request: &str, state: &str) -> Option<Result<String, ()>> {
    let path = request.lines().next()?.strip_prefix("GET ")?.split(' ').next()?;
    let query = path.split_once('?')?.1;
    let get = |k: &str| query.split('&').find_map(|p| p.split_once('=').filter(|(n, _)| *n == k)).and_then(|(_, v)| decode(v));
    if get("state")? != state {
        return None;
    }
    match get("code") {
        Some(c) if !c.is_empty() => Some(Ok(c)),
        _ => get("error").map(|_| Err(())),
    }
}

/// Access token, seconds it lasts, and the refresh token if there is a new one.
pub fn tokens(json: &str) -> Option<(String, u64, Option<String>)> {
    let v: Value = serde_json::from_str(json).ok()?;
    Some((v["access_token"].as_str()?.into(), v["expires_in"].as_u64().unwrap_or(0), v["refresh_token"].as_str().map(String::from)))
}
/// The user has taken the access back, or it ran out.
pub fn refused(json: &str) -> bool {
    serde_json::from_str::<Value>(json).is_ok_and(|v| v["error"] == "invalid_grant")
}
/// The calendar is not switched on in the project the program belongs to.
pub fn switched_off(json: &str) -> bool {
    json.contains("accessNotConfigured") || json.contains("SERVICE_DISABLED")
}

/// `2026-12-24T14:00:00Z`.
fn rfc(utc: i64) -> String {
    let s = utc.rem_euclid(DAY);
    format!("{}T{:02}:{:02}:{:02}Z", Date::of(utc).key(), s / 3600, s / 60 % 60, s % 60)
}
fn page(url: String, next: Option<&str>) -> String {
    next.map_or(url.clone(), |p| format!("{url}&pageToken={}", encode(p)))
}
pub fn calendars_url(next: Option<&str>) -> String {
    page(format!("{API}users/me/calendarList?maxResults=250&fields=nextPageToken,items(id,selected)"), next)
}
/// Both ends in UTC.
pub fn events_url(calendar: &str, from: i64, to: i64, next: Option<&str>) -> String {
    let fields = "nextPageToken,items(id,status,eventType,summary,location,start,end,attendees(self,responseStatus))";
    let url = format!("{API}calendars/{}/events?singleEvents=true&maxResults=2500&timeMin={}&timeMax={}&fields={fields}", encode(calendar), rfc(from), rfc(to));
    page(url, next)
}
pub fn new_url() -> String {
    format!("{API}calendars/primary/events")
}
pub fn event_url(id: &str) -> String {
    format!("{API}calendars/primary/events/{}", encode(id))
}
/// Always the same for the same event, so that sending it twice does not make two. `sum` is in hexadecimal letters.
pub fn id(sum: &str) -> String {
    format!("{OURS}{sum}")
}
/// An event of our own. Without a time it lasts all day, otherwise an hour.
pub fn body(id: &str, title: &str, start: i64, to_utc: &dyn Fn(i64) -> i64) -> String {
    let day = Date::of(start);
    let (from, to) = if minutes(start) == 0 {
        (json!({"date": day.key()}), json!({"date": day.add(1).key()}))
    } else {
        let t = to_utc(start);
        (json!({"dateTime": rfc(t)}), json!({"dateTime": rfc(t + 3600)}))
    };
    json!({"id": id, "status": "confirmed", "summary": title, "start": from, "end": to}).to_string()
}

fn items(json: &str) -> Option<(Vec<Value>, Option<String>)> {
    let mut v: Value = serde_json::from_str(json).ok()?;
    let next = v["nextPageToken"].as_str().map(String::from);
    Some((v["items"].as_array_mut().map(std::mem::take).unwrap_or_default(), next))
}
/// The calendars the user has ticked, and the next page.
pub fn calendars(json: &str) -> Option<(Vec<String>, Option<String>)> {
    let (v, next) = items(json)?;
    Some((v.iter().filter(|c| c["selected"] == true).filter_map(|c| c["id"].as_str()).map(String::from).collect(), next))
}
/// Events without those that were called off or declined, and the next page. `untitled` names those that hide what they are.
pub fn events(json: &str, untitled: &str, to_local: &dyn Fn(i64) -> i64) -> Option<(Vec<Meeting>, Option<String>)> {
    let (v, next) = items(json)?;
    let time = |t: &Value| match t["date"].as_str() {
        Some(d) => Some((Date::parse(d)?.at(0), true)),
        None => Some((to_local(moment(&t["dateTime"])?), false)),
    };
    let short = |v: &Value| v.as_str().unwrap_or("").trim().chars().take(TITLE).collect::<String>();
    let read = |e: &Value| {
        let declined = e["attendees"].as_array().is_some_and(|a| a.iter().any(|p| p["self"] == true && p["responseStatus"] == "declined"));
        if e["status"] == "cancelled" || e["eventType"] == "workingLocation" || declined {
            return None;
        }
        let (start, all_day) = time(&e["start"])?;
        let end = time(&e["end"]).map_or(start, |t| t.0.max(start));
        let title = Some(short(&e["summary"])).filter(|t| !t.is_empty()).unwrap_or(untitled.into());
        Some(Meeting { event: Event { title, place: short(&e["location"]), start, end, all_day }, id: e["id"].as_str()?.into() })
    };
    Some((v.iter().filter_map(read).collect(), next))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn client() -> Client {
        Client::read(r#"{"installed":{"client_id":"a.apps","client_secret":"s&s"}}"#).unwrap()
    }
    #[test]
    fn a_client_is_read_from_both_shapes() {
        assert!(Client::read(r#"{"client_id":"a.apps","client_secret":"s&s"}"#) == Some(client()));
        assert!(Client::read(r#"{"installed":{"client_id":""}}"#).is_none() && Client::read("no").is_none());
        assert!(trade_code(&client(), "http://127.0.0.1:1", "4/x", "w").contains("client_secret=s%26s&redirect_uri=http%3A%2F%2F127.0.0.1%3A1&code=4%2Fx"));
        assert!(login_url(&client(), "http://127.0.0.1:1", "st", "ch").contains("&state=st&code_challenge=ch&code_challenge_method=S256"));
    }
    #[test]
    fn base64_has_no_padding() {
        assert_eq!(["", "f", "fo", "foo", "foob"].map(|s| base64(s.as_bytes())), ["", "Zg", "Zm8", "Zm9v", "Zm9vYg"]);
        assert_eq!(base64(&[0xfb, 0xff]), "-_8");
    }
    #[test]
    fn only_the_answer_to_our_question_counts() {
        assert_eq!(answer("GET /?state=abc&code=4%2F0A&scope=x HTTP/1.1\r\nHost: a", "abc"), Some(Ok("4/0A".into())));
        assert_eq!(answer("GET /?error=access_denied&state=abc HTTP/1.1", "abc"), Some(Err(())));
        for no in ["GET /?state=zzz&code=1 HTTP/1.1", "GET /?code=1 HTTP/1.1", "GET /favicon.ico HTTP/1.1", "POST /?state=abc&code=1 HTTP/1.1", "GET /?state=abc&code=%f HTTP/1.1", ""] {
            assert_eq!(answer(no, "abc"), None, "{no}");
        }
    }
    #[test]
    fn answers_about_tokens() {
        assert_eq!(tokens(r#"{"access_token":"a","expires_in":3599}"#), Some(("a".into(), 3599, None)));
        assert_eq!(tokens(r#"{"error":"invalid_grant"}"#), None);
        assert!(refused(r#"{"error":"invalid_grant"}"#) && !refused("<html>") && !refused(r#"{"error":"invalid_client"}"#));
    }
    #[test]
    fn only_ticked_calendars() {
        let (v, next) = calendars(r#"{"items":[{"id":"me@x","selected":true},{"id":"off"}],"nextPageToken":"p 2"}"#).unwrap();
        assert_eq!((v, next.as_deref()), (vec!["me@x".to_string()], Some("p 2")));
        assert!(calendars_url(Some("p 2")).ends_with("&pageToken=p%202"));
        assert!(events_url("a#b@x", 0, DAY, None).contains("/calendars/a%23b%40x/events?singleEvents=true&maxResults=2500&timeMin=1970-01-01T00:00:00Z&timeMax=1970-01-02T00:00:00Z"));
    }
    #[test]
    fn events_in_local_time() {
        let j = r#"{"items":[
            {"id":"1","summary":"Call","location":" Room ","start":{"dateTime":"2026-12-30T10:00:00-03:00"},"end":{"dateTime":"2026-12-30T11:00:00-03:00"}},
            {"id":"smooth2","summary":"Trip","start":{"date":"2026-12-30"},"end":{"date":"2027-01-01"}},
            {"id":"3","start":{"dateTime":"2026-12-30T13:00:00Z"},"end":{"dateTime":"2026-12-30T14:00:00Z"},"attendees":[{"responseStatus":"declined"}]},
            {"id":"4","status":"cancelled"},
            {"id":"5","summary":"No","start":{"date":"2026-12-30"},"attendees":[{"self":true,"responseStatus":"declined"}]},
            {"id":"6","summary":"Home","eventType":"workingLocation","start":{"date":"2026-12-30"}},
            {"id":"7","summary":"Broken","start":{"date":"soon"}}]}"#;
        let (v, next) = events(j, "Busy", &|t| t - 3 * 3600).unwrap();
        let d = Date::new(2026, 12, 30);
        assert_eq!(next, None);
        assert_eq!(v.iter().map(|m| (m.event.title.as_str(), m.ours())).collect::<Vec<_>>(), [("Call", false), ("Trip", true), ("Busy", false)]);
        assert_eq!(v[0].event, Event { title: "Call".into(), place: "Room".into(), start: d.at(600), end: d.at(660), all_day: false });
        assert_eq!((v[1].event.start, v[1].event.end, v[1].event.all_day), (d.at(0), d.add(2).at(0), true));
        assert!(events("<html>", "Busy", &|t| t).is_none());
    }
    #[test]
    fn what_we_send_can_be_read_back() {
        let d = Date::new(2026, 12, 31);
        for (start, end, all_day) in [(d.at(23 * 60 + 30), d.at(24 * 60 + 30), false), (d.at(0), d.add(1).at(0), true)] {
            let sent = body(&id("0af"), "Almoço \"x\"", start, &|t| t + 3 * 3600);
            let (v, _) = events(&format!(r#"{{"items":[{sent}]}}"#), "Busy", &|t| t - 3 * 3600).unwrap();
            assert_eq!(v[0].event, Event { title: "Almoço \"x\"".into(), place: String::new(), start, end, all_day });
            assert!(v[0].ours() && v[0].id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'v')));
        }
    }
}
