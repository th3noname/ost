//! The settings both desktop clients share: `$XDG_CONFIG_HOME/ost/desktop.json`
//! (the Qt app's `load_settings`/`setSetting`), a flat JSON object whose
//! values are strings (`micDevice`, `speakerDevice`, `cameraDevice`,
//! `secondaryRinger`, `videoBackground`, `videoBlur`, flags as "true"/
//! "false", …). Writes read the file, change only their own keys (every
//! other key stays as it is) and replace it atomically, owner-only.
//!
//! In `--demo` the file is never touched: the settings live in memory.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

use serde_json::{Map, Value};
use teams_cli::calling::{audio, camera, ringtone};

pub type Prefs = Map<String, Value>;
/// Keys to set (`Some`) or remove (`None`).
pub type Changes<'a> = &'a [(&'a str, Option<String>)];

static DEMO: AtomicBool = AtomicBool::new(false);

fn memory() -> &'static Mutex<Prefs> {
    static M: OnceLock<Mutex<Prefs>> = OnceLock::new();
    M.get_or_init(Default::default)
}

/// `--demo`: fixtures, memory instead of the file, no engine calls.
pub fn set_demo() {
    DEMO.store(true, Ordering::Relaxed);
}

pub fn is_demo() -> bool {
    DEMO.load(Ordering::Relaxed)
}

pub fn path() -> Option<PathBuf> {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .map(|b| b.join("ost").join("desktop.json"))
}

/// The settings file's keys (empty when it is missing or not an object).
pub fn read_at(path: &Path) -> Prefs {
    std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

pub fn read() -> Prefs {
    if is_demo() {
        return memory().lock().unwrap_or_else(|e| e.into_inner()).clone();
    }
    path().map(|p| read_at(&p)).unwrap_or_default()
}

/// Read-modify-write `path`: only `changes` differ afterwards. A file that
/// exists but isn't a JSON object is left alone (error).
pub fn update_at(path: &Path, changes: Changes) -> io::Result<()> {
    let mut m: Prefs = match std::fs::read_to_string(path) {
        Ok(t) if t.trim().is_empty() => Prefs::new(),
        Ok(t) => serde_json::from_str(&t).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, format!("desktop.json: {e}")))?,
        Err(e) if e.kind() == io::ErrorKind::NotFound => Prefs::new(),
        Err(e) => return Err(e),
    };
    apply_changes(&mut m, changes);
    let text = serde_json::to_string_pretty(&m).map_err(io::Error::other)?;
    teams_cli::private_fs::write_private(path, text.as_bytes())
}

fn apply_changes(m: &mut Prefs, changes: Changes) {
    for (k, v) in changes {
        match v {
            Some(v) => {
                m.insert((*k).to_string(), Value::String(v.clone()));
            }
            None => {
                m.remove(*k);
            }
        }
    }
}

pub fn update(changes: Changes) -> io::Result<()> {
    if is_demo() {
        apply_changes(&mut memory().lock().unwrap_or_else(|e| e.into_inner()), changes);
        return Ok(());
    }
    let path = path().ok_or_else(|| io::Error::other("kein Konfigurationsordner"))?;
    update_at(&path, changes)
}

/// A string setting; "", "default" and "none" mean "not chosen".
pub fn text(m: &Prefs, k: &str) -> Option<String> {
    m.get(k).and_then(|v| v.as_str()).filter(|v| !v.is_empty() && *v != "default" && *v != "none").map(str::to_string)
}

pub fn flag(m: &Prefs, k: &str) -> bool {
    m.get(k).and_then(|v| v.as_str()) == Some("true")
}

/// The audio and camera devices to choose from.
#[derive(Clone, Debug, Default)]
pub struct Devices {
    pub mics: Vec<String>,
    pub speakers: Vec<String>,
    /// (id, name).
    pub cameras: Vec<(String, String)>,
    /// Outputs that exist only as another profile of their sound card
    /// (HDMI/DisplayPort monitors next to the analog output): choosing one
    /// switches the card to it, as GNOME's sound settings do.
    pub inactive_outputs: Vec<InactiveOutput>,
}

/// An output port reachable by switching its card's profile.
#[derive(Clone, Debug, PartialEq)]
pub struct InactiveOutput {
    pub card: String,
    pub profile: String,
    /// "PL2796QS (HDMI / DisplayPort)".
    pub label: String,
}

/// The card ports PipeWire knows but no sink offers now (`pactl`, which
/// pipewire-pulse provides; none without it).
fn inactive_outputs() -> Vec<InactiveOutput> {
    let Ok(out) = std::process::Command::new("pactl").args(["-f", "json", "list", "cards"]).output() else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    parse_inactive_outputs(&out.stdout)
}

fn parse_inactive_outputs(json: &[u8]) -> Vec<InactiveOutput> {
    let Ok(Value::Array(cards)) = serde_json::from_slice::<Value>(json) else { return Vec::new() };
    let mut found = Vec::new();
    for card in &cards {
        let (Some(name), Some(active)) = (card["name"].as_str(), card["active_profile"].as_str()) else { continue };
        let keeps_input = active.contains("input:");
        let Some(ports) = card["ports"].as_object() else { continue };
        for (port, p) in ports {
            // Output ports only (ALSA names them "…-output-…").
            if !port.contains("output") {
                continue;
            }
            if p["availability"].as_str() != Some("available") {
                continue;
            }
            let profiles: Vec<&str> = p["profiles"].as_array().map(|a| a.iter().filter_map(|v| v.as_str()).collect()).unwrap_or_default();
            if profiles.is_empty() || profiles.contains(&active) {
                continue; // already playing through a sink
            }
            let available = |pr: &str| card["profiles"][pr]["available"].as_bool().unwrap_or(false);
            let pick = profiles
                .iter()
                .copied()
                .find(|pr| available(pr) && pr.contains("input:") == keeps_input)
                .or_else(|| profiles.iter().copied().find(|pr| available(pr)));
            let Some(profile) = pick else { continue };
            let desc = p["description"].as_str().unwrap_or(port);
            let label = match p["properties"]["device.product.name"].as_str() {
                Some(product) => format!("{product} ({desc})"),
                None => desc.to_string(),
            };
            found.push(InactiveOutput { card: name.to_string(), profile: profile.to_string(), label });
        }
    }
    found
}

/// Switches the output's card to its profile and returns the name of the
/// speaker that appears (blocking, up to 3 s).
pub fn activate_output(o: &InactiveOutput) -> Result<String, String> {
    if is_demo() {
        return Ok(o.label.clone());
    }
    let before = audio::list_devices().1;
    let st = std::process::Command::new("pactl")
        .args(["set-card-profile", &o.card, &o.profile])
        .status()
        .map_err(|e| format!("pactl: {e}"))?;
    if !st.success() {
        return Err("Das Profil der Soundkarte ließ sich nicht umschalten".into());
    }
    for _ in 0..30 {
        std::thread::sleep(std::time::Duration::from_millis(100));
        if let Some(new) = audio::list_devices().1.into_iter().find(|n| !before.contains(n)) {
            return Ok(new);
        }
    }
    Err("Das Ausgabegerät erschien nicht".into())
}

/// Lists the devices (blocking: ask from a background thread). Opens no
/// microphone, speaker or camera node. `--demo`: fixtures.
pub fn list_devices() -> Devices {
    if is_demo() {
        return Devices {
            mics: vec!["Integriertes Mikrofon".into(), "USB-Headset Mikrofon".into()],
            speakers: vec!["Integrierte Lautsprecher".into(), "USB-Headset Kopfhörer".into(), "HDMI-Ausgang".into()],
            cameras: vec![("/dev/video0".into(), "Integrierte Kamera".into()), ("/dev/video2".into(), "USB-Webcam".into())],
            inactive_outputs: vec![InactiveOutput { card: "demo".into(), profile: "output:hdmi-stereo".into(), label: "PL2796QS (HDMI / DisplayPort)".into() }],
        };
    }
    let (mics, speakers) = audio::list_devices();
    Devices { mics, speakers, cameras: camera::list_devices(), inactive_outputs: inactive_outputs() }
}

/// The microphone to use from now on (None: the system's); saved for both clients.
pub fn choose_mic(name: Option<&str>) -> io::Result<()> {
    if !is_demo() {
        audio::set_preferred_devices(name.map(str::to_string), audio::preferred_devices().1);
    }
    update(&[("micDevice", Some(name.unwrap_or("default").to_string()))])
}

pub fn choose_speaker(name: Option<&str>) -> io::Result<()> {
    if !is_demo() {
        audio::set_preferred_devices(audio::preferred_devices().0, name.map(str::to_string));
    }
    update(&[("speakerDevice", Some(name.unwrap_or("default").to_string()))])
}

/// The camera for the next camera start (the engine reads it then).
pub fn choose_camera(id: Option<&str>) -> io::Result<()> {
    update(&[("cameraDevice", Some(id.unwrap_or("default").to_string()))])
}

pub fn choose_ringer(name: Option<&str>) -> io::Result<()> {
    if !is_demo() {
        ringtone::set_secondary(name.map(str::to_string));
    }
    update(&[("secondaryRinger", Some(name.unwrap_or("none").to_string()))])
}

/// One short chime on the chosen speaker (nothing in `--demo`).
pub fn test_tone() {
    if !is_demo() {
        ringtone::chime();
    }
}

#[cfg(test)]
mod tests {
    use super::{Prefs, read_at, text, update_at};

    fn dir(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("ost-gpui-prefs-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn an_update_keeps_every_other_key() {
        let d = dir("keep");
        let f = d.join("desktop.json");
        std::fs::write(&f, r#"{"theme":"dark","micDevice":"A","nested":{"x":[1,2]},"n":3}"#).unwrap();
        update_at(&f, &[("micDevice", Some("B".into())), ("speakerDevice", Some("default".into()))]).unwrap();
        let m = read_at(&f);
        assert_eq!(m["micDevice"], "B");
        assert_eq!(m["speakerDevice"], "default");
        assert_eq!(m["theme"], "dark");
        assert_eq!(m["nested"]["x"][1], 2);
        assert_eq!(m["n"], 3);
        update_at(&f, &[("micDevice", None)]).unwrap();
        assert!(!read_at(&f).contains_key("micDevice"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_missing_file_is_made_and_a_broken_one_is_left_alone() {
        let d = dir("new");
        let f = d.join("sub").join("desktop.json");
        update_at(&f, &[("videoBackground", Some("blur".into()))]).unwrap();
        assert_eq!(read_at(&f)["videoBackground"], "blur");
        std::fs::write(&f, "{ not json").unwrap();
        assert!(update_at(&f, &[("a", Some("b".into()))]).is_err());
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "{ not json");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn default_and_none_read_as_not_chosen() {
        let mut m = Prefs::new();
        m.insert("a".into(), "default".into());
        m.insert("b".into(), "none".into());
        m.insert("c".into(), "USB".into());
        assert_eq!((text(&m, "a"), text(&m, "b"), text(&m, "c"), text(&m, "d")), (None, None, Some("USB".into()), None));
    }
}

#[cfg(test)]
mod port_tests {
    use super::parse_inactive_outputs;

    #[test]
    fn hdmi_ports_of_an_analog_card_are_offered_with_their_input_kept() {
        let json = br#"[{"name":"alsa_card.pci","active_profile":"output:analog-stereo+input:analog-stereo",
          "profiles":{"output:hdmi-stereo":{"available":true},"output:hdmi-stereo+input:analog-stereo":{"available":true},
                      "output:hdmi-stereo-extra2":{"available":false},"output:analog-stereo+input:analog-stereo":{"available":true}},
          "ports":{"analog-output-speaker":{"description":"Speakers","availability":"available","profiles":["output:analog-stereo+input:analog-stereo"]},
                   "hdmi-output-0":{"description":"HDMI / DisplayPort","availability":"available","properties":{"device.product.name":"PL2796QS"},
                                    "profiles":["output:hdmi-stereo","output:hdmi-stereo+input:analog-stereo"]},
                   "hdmi-output-2":{"description":"HDMI / DisplayPort 3","availability":"not available","profiles":["output:hdmi-stereo-extra2"]}}}]"#;
        let v = parse_inactive_outputs(json);
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].label, "PL2796QS (HDMI / DisplayPort)");
        assert_eq!(v[0].profile, "output:hdmi-stereo+input:analog-stereo");
    }
}
