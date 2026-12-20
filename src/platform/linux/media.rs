use crate::platform::TrackInfo;
use serde_json::Value;
use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;
use zbus::blocking::{Connection, MessageIterator, Proxy, fdo::DBusProxy};
use zbus::zvariant::OwnedValue;
use zbus::{MatchRule, names::BusName};

#[derive(Clone, Default)]
struct PlayerState {
    playing: bool,
    track: Option<TrackInfo>,
}

#[derive(Default)]
struct MediaHubState {
    mpris_playing: bool,
    mpris_track: Option<TrackInfo>,
    audio_playing: bool,
    audio_track: Option<TrackInfo>,
    last_emitted: (bool, Option<TrackInfo>),
}

impl MediaHubState {
    fn combined(&self) -> (bool, Option<TrackInfo>) {
        if self.mpris_playing {
            (true, self.mpris_track.clone().or_else(|| self.audio_track.clone()))
        } else if self.audio_playing {
            (true, self.audio_track.clone())
        } else {
            (false, None)
        }
    }
}

fn update_hub<F>(hub: &Arc<Mutex<MediaHubState>>, on_change: &F, update: impl FnOnce(&mut MediaHubState))
where
    F: Fn(bool, Option<TrackInfo>),
{
    let emit = {
        let mut st = hub.lock().unwrap_or_else(|e| e.into_inner());
        update(&mut st);
        let cur = st.combined();
        if cur != st.last_emitted {
            st.last_emitted = cur.clone();
            Some(cur)
        } else {
            None
        }
    };
    if let Some((playing, track)) = emit {
        on_change(playing, track);
    }
}

fn parse_metadata_value(val: &OwnedValue) -> Option<TrackInfo> {
    let dict = <HashMap<String, OwnedValue>>::try_from(val.clone()).ok()?;
    let title = dict
        .get("xesam:title")
        .and_then(|v| <String>::try_from(v.clone()).ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())?;

    let artist = dict.get("xesam:artist").and_then(|v| {
        if let Ok(list) = <Vec<String>>::try_from(v.clone()) {
            let joined = list
                .into_iter()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(", ");
            if joined.is_empty() { None } else { Some(joined) }
        } else if let Ok(single) = <String>::try_from(v.clone()) {
            let t = single.trim().to_string();
            if t.is_empty() { None } else { Some(t) }
        } else {
            None
        }
    });

    Some(TrackInfo { title, artist })
}

fn query_player_state(conn: &Connection, dest: &str) -> PlayerState {
    let Ok(proxy) = Proxy::new(
        conn,
        dest,
        "/org/mpris/MediaPlayer2",
        "org.freedesktop.DBus.Properties",
    ) else {
        return PlayerState::default();
    };
    let playing = proxy
        .call::<_, _, OwnedValue>("Get", &("org.mpris.MediaPlayer2.Player", "PlaybackStatus"))
        .ok()
        .and_then(|v| <String>::try_from(v).ok())
        .is_some_and(|s| s == "Playing");

    let track = proxy
        .call::<_, _, OwnedValue>("Get", &("org.mpris.MediaPlayer2.Player", "Metadata"))
        .ok()
        .and_then(|v| parse_metadata_value(&v));

    PlayerState { playing, track }
}

fn summarize_players(players: &HashMap<String, PlayerState>) -> (bool, Option<TrackInfo>) {
    let mut playing_track = None;
    let mut any_playing = false;
    for st in players.values() {
        if st.playing {
            any_playing = true;
            if playing_track.is_none() {
                playing_track = st.track.clone();
            }
        }
    }
    (any_playing, playing_track)
}

fn is_ignored_role(role: &str) -> bool {
    matches!(
        role.trim().to_ascii_lowercase().as_str(),
        "event" | "notification" | "phone" | "a11y" | "test"
    )
}

fn is_ignored_app(app: &str, bin: &str) -> bool {
    let combined = format!("{} {}", app.to_ascii_lowercase(), bin.to_ascii_lowercase());
    ["dunst", "mako", "swaync", "speech-dispatcher", "canberra", "knotify"]
        .iter()
        .any(|k| combined.contains(k))
}

fn is_generic_stream_title(title: &str, app_name: &str) -> bool {
    let t = title.trim();
    if t.is_empty() || t.eq_ignore_ascii_case(app_name.trim()) {
        return true;
    }
    let tl = t.to_ascii_lowercase();
    matches!(
        tl.as_str(),
        "audiostream"
            | "playback"
            | "audio playback"
            | "alsa plug-in"
            | "audioipc"
            | "output"
            | "stream"
    ) || tl.starts_with("av://")
        || tl.starts_with("lavfi")
}

pub fn parse_pactl_sink_inputs_json(raw: &str) -> (bool, Option<TrackInfo>) {
    let Ok(Value::Array(items)) = serde_json::from_str::<Value>(raw) else {
        return (false, None);
    };
    let mut active = false;
    let mut best_track: Option<TrackInfo> = None;

    for item in items {
        let corked = item.get("corked").and_then(|v| v.as_bool()).unwrap_or(false);
        let mute = item.get("mute").and_then(|v| v.as_bool()).unwrap_or(false);
        if corked || mute {
            continue;
        }
        let Some(props) = item.get("properties").and_then(|v| v.as_object()) else {
            continue;
        };

        let role = props
            .get("media.role")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        if is_ignored_role(role) {
            continue;
        }

        let app_name = props
            .get("application.name")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let bin_name = props
            .get("application.process.binary")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        if is_ignored_app(app_name, bin_name) {
            continue;
        }

        active = true;
        if best_track.is_none() {
            let candidate = props
                .get("media.title")
                .and_then(|v| v.as_str())
                .or_else(|| props.get("media.name").and_then(|v| v.as_str()))
                .unwrap_or("")
                .trim();

            if !is_generic_stream_title(candidate, app_name) {
                let artist = props
                    .get("media.artist")
                    .and_then(|v| v.as_str())
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .or_else(|| {
                        let a = app_name.trim();
                        if a.is_empty() { None } else { Some(a.to_string()) }
                    });
                best_track = Some(TrackInfo {
                    title: candidate.to_string(),
                    artist,
                });
            }
        }
    }

    (active, best_track)
}

fn parse_pw_dump_json(raw: &str) -> (bool, Option<TrackInfo>) {
    let Ok(Value::Array(objs)) = serde_json::from_str::<Value>(raw) else {
        return (false, None);
    };
    let mut active = false;
    let mut best_track: Option<TrackInfo> = None;

    for obj in objs {
        let Some(info) = obj.get("info").and_then(|v| v.as_object()) else {
            continue;
        };
        let state = info.get("state").and_then(|v| v.as_str()).unwrap_or("");
        if state != "running" {
            continue;
        }
        let Some(props) = info.get("props").and_then(|v| v.as_object()) else {
            continue;
        };
        let media_class = props
            .get("media.class")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        if media_class != "Stream/Output/Audio" {
            continue;
        }
        let role = props
            .get("media.role")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        if is_ignored_role(role) {
            continue;
        }
        let app_name = props
            .get("application.name")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let bin_name = props
            .get("application.process.binary")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        if is_ignored_app(app_name, bin_name) {
            continue;
        }

        active = true;
        if best_track.is_none() {
            let candidate = props
                .get("media.title")
                .and_then(|v| v.as_str())
                .or_else(|| props.get("media.name").and_then(|v| v.as_str()))
                .unwrap_or("")
                .trim();
            if !is_generic_stream_title(candidate, app_name) {
                best_track = Some(TrackInfo {
                    title: candidate.to_string(),
                    artist: if app_name.trim().is_empty() {
                        None
                    } else {
                        Some(app_name.trim().to_string())
                    },
                });
            }
        }
    }
    (active, best_track)
}

fn query_audio_streams() -> (bool, Option<TrackInfo>) {
    if let Ok(out) = Command::new("pactl")
        .env("LC_ALL", "C")
        .args(["-f", "json", "list", "sink-inputs"])
        .stderr(Stdio::null())
        .output()
    {
        if out.status.success() {
            let raw = String::from_utf8_lossy(&out.stdout);
            return parse_pactl_sink_inputs_json(&raw);
        }
    }
    if let Ok(out) = Command::new("pw-dump")
        .env("LC_ALL", "C")
        .stderr(Stdio::null())
        .output()
    {
        if out.status.success() {
            let raw = String::from_utf8_lossy(&out.stdout);
            return parse_pw_dump_json(&raw);
        }
    }
    (false, None)
}

pub fn spawn_mpris_listener<F>(on_change: F)
where
    F: Fn(bool, Option<TrackInfo>) + Send + Sync + 'static,
{
    let hub = Arc::new(Mutex::new(MediaHubState::default()));
    let cb = Arc::new(on_change);

    // 1. D-Bus MPRIS listener (rich track metadata + instant state)
    let mpris_hub = hub.clone();
    let mpris_cb = cb.clone();
    std::thread::Builder::new()
        .name("hakimi-mpris".to_string())
        .spawn(move || {
            let Ok(conn) = Connection::session() else {
                return;
            };
            let Ok(dbus) = DBusProxy::new(&conn) else {
                return;
            };

            let mut players: HashMap<String, PlayerState> = HashMap::new();
            if let Ok(names) = dbus.list_names() {
                for name in names {
                    let s = name.as_str();
                    if s.starts_with("org.mpris.MediaPlayer2.") {
                        if let Ok(bus_name) = BusName::try_from(s) {
                            if let Ok(owner) = dbus.get_name_owner(bus_name) {
                                let st = query_player_state(&conn, owner.as_str());
                                players.insert(owner.to_string(), st);
                            }
                        }
                    }
                }
            }

            let initial = summarize_players(&players);
            update_hub(&mpris_hub, &*mpris_cb, |h| {
                h.mpris_playing = initial.0;
                h.mpris_track = initial.1;
            });

            if let Ok(rule1) = MatchRule::builder()
                .msg_type(zbus::message::Type::Signal)
                .interface("org.freedesktop.DBus.Properties")
                .and_then(|b| b.member("PropertiesChanged"))
                .and_then(|b| b.add_arg("org.mpris.MediaPlayer2.Player"))
            {
                let _ = dbus.add_match_rule(rule1.build());
            }

            if let Ok(rule2) = MatchRule::builder()
                .msg_type(zbus::message::Type::Signal)
                .sender("org.freedesktop.DBus")
                .and_then(|b| b.interface("org.freedesktop.DBus"))
                .and_then(|b| b.member("NameOwnerChanged"))
            {
                let _ = dbus.add_match_rule(rule2.build());
            }

            let iter = MessageIterator::from(&conn);
            for msg_res in iter {
                let Ok(msg) = msg_res else {
                    continue;
                };
                let hdr = msg.header();
                let iface = hdr.interface().map(|i| i.as_str()).unwrap_or("");
                let member = hdr.member().map(|m| m.as_str()).unwrap_or("");

                if iface == "org.freedesktop.DBus.Properties" && member == "PropertiesChanged" {
                    let sender = hdr
                        .sender()
                        .map(|s| s.as_str().to_string())
                        .unwrap_or_default();
                    if sender.is_empty() {
                        continue;
                    }
                    if let Ok((prop_iface, changed, _invalidated)) = msg
                        .body()
                        .deserialize::<(String, HashMap<String, OwnedValue>, Vec<String>)>()
                    {
                        if prop_iface == "org.mpris.MediaPlayer2.Player" {
                            let entry = players.entry(sender).or_default();
                            if let Some(val) = changed.get("PlaybackStatus") {
                                if let Ok(status) = <&str>::try_from(val) {
                                    entry.playing = status == "Playing";
                                }
                            }
                            if let Some(val) = changed.get("Metadata") {
                                if let Some(tr) = parse_metadata_value(val) {
                                    entry.track = Some(tr);
                                }
                            }
                        }
                    }
                } else if iface == "org.freedesktop.DBus" && member == "NameOwnerChanged" {
                    if let Ok((name, old_owner, new_owner)) =
                        msg.body().deserialize::<(String, String, String)>()
                    {
                        if name.starts_with("org.mpris.MediaPlayer2.") {
                            if !old_owner.is_empty() {
                                players.remove(&old_owner);
                            }
                            if !new_owner.is_empty() {
                                let st = query_player_state(&conn, &new_owner);
                                players.insert(new_owner, st);
                            }
                        }
                    }
                }

                let summary = summarize_players(&players);
                update_hub(&mpris_hub, &*mpris_cb, |h| {
                    h.mpris_playing = summary.0;
                    h.mpris_track = summary.1;
                });
            }
        })
        .ok();

    // 2. PipeWire / PulseAudio active sink-input listener (catches mpv, games, browsers without MPRIS)
    std::thread::Builder::new()
        .name("hakimi-audio".to_string())
        .spawn(move || {
            let init = query_audio_streams();
            update_hub(&hub, &*cb, |h| {
                h.audio_playing = init.0;
                h.audio_track = init.1;
            });

            loop {
                let mut cmd = Command::new("pactl");
                cmd.env("LC_ALL", "C")
                    .arg("subscribe")
                    .stdin(Stdio::null())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::null());
                unsafe {
                    cmd.pre_exec(|| {
                        libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
                        Ok(())
                    });
                }

                if let Ok(mut child) = cmd.spawn() {
                    if let Some(stdout) = child.stdout.take() {
                        let (ev_tx, ev_rx) = mpsc::channel::<()>();
                        let reader_thread = std::thread::Builder::new()
                            .name("hakimi-pactl-read".to_string())
                            .spawn(move || {
                                let reader = BufReader::new(stdout);
                                for line in reader.lines().map_while(Result::ok) {
                                    if line.contains("sink-input") {
                                        let _ = ev_tx.send(());
                                    }
                                }
                            });

                        while ev_rx.recv().is_ok() {
                            // Coalesce rapid sink-input bursts & filter sub-120ms notification dings
                            std::thread::sleep(Duration::from_millis(120));
                            while ev_rx.try_recv().is_ok() {}
                            let st = query_audio_streams();
                            update_hub(&hub, &*cb, |h| {
                                h.audio_playing = st.0;
                                h.audio_track = st.1;
                            });
                        }

                        if let Ok(handle) = reader_thread {
                            let _ = handle.join();
                        }
                    }
                    let _ = child.kill();
                    let _ = child.wait();
                    std::thread::sleep(Duration::from_secs(2));
                } else {
                    // Fallback polling via pw-dump when pactl is unavailable
                    std::thread::sleep(Duration::from_secs(2));
                    let st = query_audio_streams();
                    update_hub(&hub, &*cb, |h| {
                        h.audio_playing = st.0;
                        h.audio_track = st.1;
                    });
                }
            }
        })
        .ok();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_pactl_sink_inputs_for_mpv_and_ignores_notifications() {
        let mpv_active = r#"[
          {
            "index": 42,
            "corked": false,
            "mute": false,
            "properties": {
              "application.name": "mpv",
              "application.process.binary": "mpv",
              "media.name": "Frieren EP01.mkv",
              "media.role": "video"
            }
          }
        ]"#;
        let (playing, track) = parse_pactl_sink_inputs_json(mpv_active);
        assert!(playing);
        assert_eq!(
            track,
            Some(TrackInfo {
                title: "Frieren EP01.mkv".to_string(),
                artist: Some("mpv".to_string())
            })
        );

        let mpv_paused = r#"[
          {
            "index": 42,
            "corked": true,
            "mute": false,
            "properties": {
              "application.name": "mpv",
              "media.name": "Frieren EP01.mkv"
            }
          }
        ]"#;
        assert_eq!(parse_pactl_sink_inputs_json(mpv_paused), (false, None));

        let notify_only = r#"[
          {
            "index": 43,
            "corked": false,
            "mute": false,
            "properties": {
              "application.name": "libcanberra",
              "media.role": "event",
              "media.name": "bell"
            }
          }
        ]"#;
        assert_eq!(parse_pactl_sink_inputs_json(notify_only), (false, None));

        let generic_browser = r#"[
          {
            "index": 44,
            "corked": false,
            "mute": false,
            "properties": {
              "application.name": "Firefox",
              "media.name": "AudioStream"
            }
          }
        ]"#;
        assert_eq!(parse_pactl_sink_inputs_json(generic_browser), (true, None));
    }
}
