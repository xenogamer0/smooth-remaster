//! Parsing JSON output from `spotify_cli.exe`.
use serde_json::Value;

/// Extract the current track URI from `spotify_cli.exe now-playing --format json`.
pub fn now_playing_uri(json: &str) -> Option<String> {
    let v: Value = serde_json::from_str(json).ok()?;
    let uri = v.get("currently_playing")?.get("uri")?.as_str()?.trim();
    (!uri.is_empty()).then(|| uri.to_owned())
}

/// Extract whether the track is saved from `spotify_cli.exe library contains <uri> --format json`.
pub fn library_contains(json: &str) -> Option<bool> {
    let v: Value = serde_json::from_str(json).ok()?;
    v.get("contains")?.as_object()?.values().next()?.as_bool()
}

/// Extract the active device's volume (0.0–1.0) from `spotify_cli.exe devices list --format json`.
pub fn active_device_volume(json: &str) -> Option<f32> {
    let v: Value = serde_json::from_str(json).ok()?;
    let list = v.get("devices")?.as_array()?;
    let active = list.iter().find(|d| d.get("is_active").and_then(|a| a.as_bool()) == Some(true))?;
    if active.get("capabilities").and_then(|c| c.get("disable_volume")).and_then(|b| b.as_bool()) == Some(true) {
        return None;
    }
    let vol = active.get("volume")?.as_f64()?;
    if !vol.is_finite() {
        return None;
    }
    Some((vol as f32 / 100.0).clamp(0.0, 1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn now_playing_handles_complete_missing_and_broken() {
        let sample = r#"{"currently_playing":{"description":"Something Real - Extended - Nu Aspect","uri":"spotify:track:25og","context_description":"Relax and Work","is_playing":false}}"#;
        assert_eq!(now_playing_uri(sample).as_deref(), Some("spotify:track:25og"));
        assert_eq!(now_playing_uri(r#"{"currently_playing":null}"#), None);
        assert_eq!(now_playing_uri(r#"{"currently_playing":{"uri":""}}"#), None);
        assert_eq!(now_playing_uri("{not json"), None);
    }

    #[test]
    fn library_contains_handles_complete_missing_and_broken() {
        assert_eq!(library_contains(r#"{"contains":{"spotify:track:25og":true}}"#), Some(true));
        assert_eq!(library_contains(r#"{"contains":{"spotify:track:25og":false}}"#), Some(false));
        assert_eq!(library_contains(r#"{"contains":{}}"#), None);
        assert_eq!(library_contains(r#"{"other":1}"#), None);
        assert_eq!(library_contains("{broken"), None);
    }

    #[test]
    fn active_device_volume_handles_complete_missing_and_broken() {
        let full = r#"{"active_device_id":"6b","devices":[{"device_id":"6b","name":"PC","volume":100,"is_active":true,"capabilities":{"disable_volume":false}},{"device_id":"d2","name":"TV","volume":0,"is_active":false,"capabilities":{"disable_volume":true}}]}"#;
        assert_eq!(active_device_volume(full), Some(1.0));
        // Volume is always 0-100: 1 means 1%, not 100%.
        let one_pct = r#"{"active_device_id":"6b","devices":[{"device_id":"6b","name":"PC","volume":1,"is_active":true,"capabilities":{"disable_volume":false}}]}"#;
        assert_eq!(active_device_volume(one_pct), Some(0.01));
        let disabled = r#"{"active_device_id":"d2","devices":[{"device_id":"d2","name":"TV","volume":0,"is_active":true,"capabilities":{"disable_volume":true}}]}"#;
        assert_eq!(active_device_volume(disabled), None);
        assert_eq!(active_device_volume(r#"{"devices":[{"is_active":false,"volume":50}]}"#), None);
        assert_eq!(active_device_volume(r#"{"devices":[]}"#), None);
        assert_eq!(active_device_volume("{broken"), None);
    }
}
