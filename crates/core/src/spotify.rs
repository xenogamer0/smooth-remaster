//! Parsing JSON output from `spotify_cli.exe`.
use serde_json::Value;

/// Extract the current track URI from `spotify_cli.exe now-playing`.
pub fn now_playing_uri(json: &str) -> Option<String> {
    let v: Value = serde_json::from_str(json).ok()?;
    let uri = v
        .get("uri")
        .or_else(|| v.get("item").and_then(|i| i.get("uri")))
        .or_else(|| v.get("track").and_then(|t| t.get("uri")))
        .and_then(|u| u.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())?;
    Some(uri.to_owned())
}

/// Extract whether the track is saved from `spotify_cli.exe library contains <uri>`.
pub fn library_contains(output: &str) -> Option<bool> {
    let trimmed = output.trim();
    if trimmed.eq_ignore_ascii_case("true") {
        return Some(true);
    }
    if trimmed.eq_ignore_ascii_case("false") {
        return Some(false);
    }
    let v: Value = serde_json::from_str(trimmed).ok()?;
    if let Some(b) = v.as_bool() {
        return Some(b);
    }
    if let Some(arr) = v.as_array() {
        return arr.first().and_then(|x| x.as_bool());
    }
    if let Some(obj) = v.as_object() {
        for key in ["contains", "saved", "liked", "in_library"] {
            if let Some(b) = obj.get(key).and_then(|x| x.as_bool()) {
                return Some(b);
            }
        }
    }
    None
}

/// Extract the active device's volume (0.0–1.0) from `spotify_cli.exe devices list`.
pub fn active_device_volume(json: &str) -> Option<f32> {
    let v: Value = serde_json::from_str(json).ok()?;
    let list = v.as_array().or_else(|| v.get("devices").and_then(|d| d.as_array()))?;
    let active = list.iter().find(|d| d.get("is_active").and_then(|a| a.as_bool()) == Some(true))?;
    if let Some(pct) = active.get("volume_percent").and_then(|x| x.as_f64()) {
        if pct.is_finite() {
            return Some((pct as f32 / 100.0).clamp(0.0, 1.0));
        }
    }
    if let Some(vol) = active.get("volume").and_then(|x| x.as_f64()) {
        if vol.is_finite() {
            let scaled = if vol > 1.0 { vol / 100.0 } else { vol };
            return Some((scaled as f32).clamp(0.0, 1.0));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn now_playing_handles_complete_missing_and_broken() {
        assert_eq!(now_playing_uri(r#"{"uri":"spotify:track:123","name":"Song"}"#).as_deref(), Some("spotify:track:123"));
        assert_eq!(now_playing_uri(r#"{"item":{"uri":"spotify:track:456"}}"#).as_deref(), Some("spotify:track:456"));
        assert_eq!(now_playing_uri(r#"{"name":"Song"}"#), None);
        assert_eq!(now_playing_uri(r#"{"uri":""}"#), None);
        assert_eq!(now_playing_uri("{not json"), None);
    }

    #[test]
    fn library_contains_handles_complete_missing_and_broken() {
        assert_eq!(library_contains("true\n"), Some(true));
        assert_eq!(library_contains("false"), Some(false));
        assert_eq!(library_contains("[true]"), Some(true));
        assert_eq!(library_contains(r#"{"contains":false}"#), Some(false));
        assert_eq!(library_contains(r#"{"other":1}"#), None);
        assert_eq!(library_contains("[]"), None);
        assert_eq!(library_contains("{broken"), None);
    }

    #[test]
    fn active_device_volume_handles_complete_missing_and_broken() {
        let full = r#"{"devices":[{"id":"1","is_active":false,"volume_percent":90},{"id":"2","is_active":true,"volume_percent":45}]}"#;
        assert_eq!(active_device_volume(full), Some(0.45));
        assert_eq!(active_device_volume(r#"[{"is_active":true,"volume":0.7}]"#), Some(0.7));
        assert_eq!(active_device_volume(r#"{"devices":[{"is_active":true}]}"#), None);
        assert_eq!(active_device_volume(r#"{"devices":[{"is_active":false,"volume_percent":50}]}"#), None);
        assert_eq!(active_device_volume(r#"{"devices":[]}"#), None);
        assert_eq!(active_device_volume("{broken"), None);
    }
}
