//! The same settings on several computers, through a folder that another program keeps in step.
use crate::config::Config;
use std::collections::{BTreeMap, HashSet};
use toml::{Table, Value};

/// The file in that folder.
pub const FILE: &str = "smooth-sync.toml";
/// What belongs to one computer and stays on it.
const LOCAL: [(&str, &str); 7] = [("tools", ""), ("general", "welcomed"), ("bar", "drive"), ("bar", "adapter"), ("bar", "card"), ("bar", "screens"), ("ai", "sources")];

/// Every text of the settings, the names of keys too, through `f`.
fn walk(t: &mut Table, f: &mut impl FnMut(&str) -> Option<String>) {
    fn value(v: &mut Value, f: &mut impl FnMut(&str) -> Option<String>) {
        match v {
            Value::String(s) => {
                if let Some(new) = f(s) {
                    *s = new;
                }
            }
            Value::Array(a) => a.iter_mut().for_each(|v| value(v, f)),
            Value::Table(t) => walk(t, f),
            _ => {}
        }
    }
    for (k, mut v) in std::mem::take(t) {
        value(&mut v, f);
        t.insert(f(&k).unwrap_or(k), v);
    }
}

/// What is written into the folder: the settings, and the names of the apps in them, as each computer has its own ids.
/// `apps` are pairs of id and name.
pub fn share(cfg: &Config, apps: &[(&str, &str)]) -> Option<String> {
    let mut t = Table::try_from(cfg).ok()?;
    let mut used = HashSet::new();
    walk(&mut t, &mut |s| {
        used.insert(s.to_string());
        None
    });
    let names: Table = apps.iter().filter(|a| used.contains(a.0)).map(|a| (a.0.to_string(), Value::String(a.1.to_string()))).collect();
    t.insert("names".into(), Value::Table(names));
    toml::to_string_pretty(&t).ok()
}

/// The settings from the folder, as they are to be here. `None` if the file is not whole.
pub fn take(text: &str, here: &Config, apps: &[(&str, &str)]) -> Option<Config> {
    let mut t: Table = text.parse().ok()?;
    let Some(Value::Table(names)) = t.remove("names") else { return None };
    let ids: BTreeMap<&str, &str> =
        names.iter().filter(|(id, _)| !apps.iter().any(|a| a.0 == id.as_str())).filter_map(|(id, name)| Some((id.as_str(), apps.iter().find(|a| Some(a.1) == name.as_str())?.0))).collect();
    walk(&mut t, &mut |s| ids.get(s).map(|id| id.to_string()));
    let mine = Table::try_from(here).ok()?;
    for (section, key) in LOCAL {
        let (into, from, key) = match key {
            "" => (Some(&mut t), Some(&mine), section),
            _ => (t.get_mut(section).and_then(Value::as_table_mut), mine.get(section).and_then(Value::as_table), key),
        };
        let Some(into) = into else { continue };
        match from.and_then(|f| f.get(key)) {
            Some(v) => into.insert(key.into(), v.clone()),
            None => into.remove(key),
        };
    }
    Config::given(&toml::to_string(&t).ok()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apps_go_by_their_name_and_what_is_of_one_computer_stays() {
        let mut a = Config::default();
        a.bar.pins = Some(vec!["a.spotify".into(), "a.only".into()]);
        a.bar.icon_size = 31.0;
        a.bar.drive = "E".into();
        let text = share(&a, &[("a.spotify", "Spotify"), ("a.only", "Only"), ("a.other", "Other")]).unwrap();
        assert!(!text.contains("a.other"), "only the names that are needed");
        let mut b = Config::default();
        b.bar.drive = "C".into();
        let got = take(&text, &b, &[("b.spotify", "Spotify")]).unwrap();
        assert_eq!(got.bar.pins, Some(vec!["b.spotify".to_string(), "a.only".into()]));
        assert_eq!((got.bar.icon_size, got.bar.drive.as_str()), (31.0, "C"));
        assert_eq!(take("[bar", &b, &[]), None);
    }
}
