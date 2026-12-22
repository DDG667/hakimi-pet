use crate::platform::TrackInfo;
use serde_json::Value;
use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;
use zbus::blocking::{fdo::DBusProxy, Connection, MessageIterator, Proxy};
use zbus::zvariant::OwnedValue;
use zbus::{names::BusName, MatchRule};

#[derive(Clone, Default)]
struct PlayerState {
    bus_name: String,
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
            (
                true,
                self.mpris_track
                    .clone()
                    .or_else(|| self.audio_track.clone()),
            )
        } else if self.audio_playing {
            (true, self.audio_track.clone())
        } else {
            (false, None)
        }
    }
}

fn update_hub<F>(
    hub: &Arc<Mutex<MediaHubState>>,
    on_change: &F,
    update: impl FnOnce(&mut MediaHubState),
) where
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

fn is_junk_title(title: &str) -> bool {
    let tl = title.trim().to_ascii_lowercase();
    tl.is_empty()
        || tl.starts_with("http://")
        || tl.starts_with("https://")
        || tl.starts_with("blob:")
        || tl.starts_with("about:")
}

fn is_browser_player(bus_name: &str) -> bool {
    let bl = bus_name.to_ascii_lowercase();
    [
        "firefox",
        "chromium",
        "chrome",
        "brave",
        "vivaldi",
        "edge",
        "zen",
        "librewolf",
        "waterfox",
        "opera",
    ]
    .iter()
    .any(|k| bl.contains(k))
}

fn strip_media_ext(title: &str) -> String {
    let t = title.trim();
    const EXTS: &[&str] = &[
        ".mkv", ".mp4", ".mp3", ".flac", ".webm", ".opus", ".m4a", ".wav", ".avi", ".ogg",
    ];
    let tl = t.to_ascii_lowercase();
    for ext in EXTS {
        if tl.ends_with(ext) && t.len() > ext.len() {
            return t[..t.len() - ext.len()].trim_end().to_string();
        }
    }
    t.to_string()
}

fn parse_metadata_value(val: &OwnedValue) -> Option<TrackInfo> {
    let dict = <HashMap<String, OwnedValue>>::try_from(val.clone()).ok()?;
    let title = dict
        .get("xesam:title")
        .and_then(|v| <String>::try_from(v.clone()).ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !is_junk_title(s))?;

    let artist = dict.get("xesam:artist").and_then(|v| {
        if let Ok(list) = <Vec<String>>::try_from(v.clone()) {
            let joined = list
                .into_iter()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(", ");
            if joined.is_empty() {
                None
            } else {
                Some(joined)
            }
        } else if let Ok(single) = <String>::try_from(v.clone()) {
            let t = single.trim().to_string();
            if t.is_empty() {
                None
            } else {
                Some(t)
            }
        } else {
            None
        }
    });

    Some(TrackInfo { title, artist })
}

fn query_player_state(conn: &Connection, dest: &str, bus_name: &str) -> PlayerState {
    let Ok(proxy) = Proxy::new(
        conn,
        dest,
        "/org/mpris/MediaPlayer2",
        "org.freedesktop.DBus.Properties",
    ) else {
        return PlayerState {
            bus_name: bus_name.to_string(),
            ..Default::default()
        };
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

    PlayerState {
        bus_name: bus_name.to_string(),
        playing,
        track,
    }
}

fn summarize_players(players: &HashMap<String, PlayerState>) -> (bool, Option<TrackInfo>) {
    struct RankedPlayer<'a> {
        score: (bool, bool, bool),
        bus_name: &'a str,
        track: Option<TrackInfo>,
    }
    let mut best: Option<RankedPlayer<'_>> = None;
    for st in players.values() {
        if !st.playing {
            continue;
        }
        let has_title = st.track.is_some();
        let has_both = st
            .track
            .as_ref()
            .is_some_and(|t| t.artist.as_deref().is_some_and(|a| !a.is_empty()));
        let dedicated = !st.bus_name.is_empty() && !is_browser_player(&st.bus_name);
        let score = (has_both, has_title, dedicated);
        let replace = match &best {
            None => true,
            Some(cur) => {
                score > cur.score || (score == cur.score && st.bus_name.as_str() < cur.bus_name)
            }
        };
        if replace {
            best = Some(RankedPlayer {
                score,
                bus_name: st.bus_name.as_str(),
                track: st.track.clone(),
            });
        }
    }
    match best {
        Some(b) => (true, b.track),
        None => (false, None),
    }
}

fn is_ignored_role(role: &str) -> bool {
    matches!(
        role.trim().to_ascii_lowercase().as_str(),
        "event"
            | "notification"
            | "phone"
            | "communication"
            | "a11y"
            | "accessibility"
            | "test"
            | "filter"
            | "production"
            | "capture"
            | "game"
            | "gaming"
            | "sfx"
            | "alert"
            | "voice"
            | "video-call"
    )
}

fn is_explicit_media_role(role: &str) -> bool {
    matches!(role.trim().to_ascii_lowercase().as_str(), "music" | "video")
}

fn is_known_media_player(app: &str, bin: &str) -> bool {
    let combined = format!("{} {}", app.to_ascii_lowercase(), bin.to_ascii_lowercase());
    [
        "qqmusic",
        "netease",
        "yesplaymusic",
        "spotify",
        "spotify_player",
        "ncspot",
        "cloudmusic",
        "lx-music",
        "musicfox",
        "mpv",
        "vlc",
        "celluloid",
        "haruna",
        "amberol",
        "audacious",
        "deadbeef",
        "rhythmbox",
        "cmus",
        "feeluown",
        "strawberry",
        "clementine",
        "elisa",
        "kodi",
        "ffplay",
        "mplayer",
        "smplayer",
        "totem",
        "clapper",
        "showtime",
        "lollypop",
        "quodlibet",
        "g4music",
        "gapless",
        "foobar2000",
        "potplayer",
        "iina",
        "plex",
        "jellyfin",
        "wiliwili",
        "bilibili",
        "freetube",
        "mpd",
        "mopidy",
        "cider",
        "tidal",
        "youtube-music",
        "pear-desktop",
        "nuclear",
        "harmonoid",
        "sayonara",
        "amarok",
        "kaffeine",
        "dragon",
        "parole",
        "baka-mplayer",
        "mocp",
        "mpg123",
        "ogg123",
        "gstreamer",
        "gst-launch",
    ]
    .iter()
    .any(|k| combined.contains(k))
}

fn is_known_browser(app: &str, bin: &str) -> bool {
    let combined = format!("{} {}", app.to_ascii_lowercase(), bin.to_ascii_lowercase());
    [
        "firefox",
        "librewolf",
        "zen",
        "floorp",
        "waterfox",
        "chromium",
        "chrome",
        "brave",
        "vivaldi",
        "msedge",
        "edge",
        "opera",
        "thorium",
        "epiphany",
        "falkon",
        "qutebrowser",
        "ladybird",
        "midori",
    ]
    .iter()
    .any(|k| combined.contains(k))
}

fn is_game_stream(props: &serde_json::Map<String, Value>, app: &str, bin: &str) -> bool {
    if is_known_media_player(app, bin) {
        return false;
    }
    if bin.trim().to_ascii_lowercase().ends_with(".exe") {
        return true;
    }
    let node_name = props
        .get("node.name")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let media_name = props
        .get("media.name")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let combined = format!(
        "{} {} {} {}",
        app.to_ascii_lowercase(),
        bin.to_ascii_lowercase(),
        node_name.to_ascii_lowercase(),
        media_name.to_ascii_lowercase()
    );
    if [
        "wine64",
        "wine-preloader",
        "wineserver",
        "proton",
        "gamescope",
        "gamemode",
        "lutris",
        "heroic",
        "bottles",
        "umu-run",
        "fmod",
        "wwise",
        "openal",
        "faudio",
        "xaudio",
        "directsound",
        "retroarch",
        "dolphin-emu",
        "pcsx2",
        "rpcs3",
        "ryujinx",
        "yuzu",
        "suyu",
        "citra",
        "cemu",
        "ppsspp",
        "duckstation",
        "mame",
        "scummvm",
        "minecraft",
        "prismlauncher",
        "hmcl",
        "osu!",
        "steam",
        "reaper",
        "godot",
        "unity",
        "unreal",
    ]
    .iter()
    .any(|k| combined.contains(k))
    {
        return true;
    }
    combined
        .split(|c: char| !c.is_alphanumeric())
        .any(|tok| matches!(tok, "wine" | "sdl" | "osu"))
}

fn is_likely_media_stream(
    role: &str,
    props: &serde_json::Map<String, Value>,
    app: &str,
    bin: &str,
) -> bool {
    if is_ignored_role(role) || is_ignored_app(app, bin) || is_game_stream(props, app, bin) {
        return false;
    }
    is_known_media_player(app, bin) || is_known_browser(app, bin) || is_explicit_media_role(role)
}

fn is_ignored_app(app: &str, bin: &str) -> bool {
    if is_known_media_player(app, bin) {
        return false;
    }
    let combined = format!("{} {}", app.to_ascii_lowercase(), bin.to_ascii_lowercase());
    if [
        "dunst",
        "mako",
        "swaync",
        "speech-dispatcher",
        "canberra",
        "knotify",
        "discord",
        "vesktop",
        "teamspeak",
        "mumble",
        "zoom",
        "slack",
        "telegram",
        "wechat",
        "skype",
        "signal",
        "pavucontrol",
        "easyeffects",
        "jamesdsp",
        "carla",
        "helvum",
        "qpwgraph",
        "pipewire",
        "wireplumber",
        "xdg-desktop-portal",
        "gnome-shell",
        "plasmashell",
        "fcitx",
        "ibus",
        "orca",
        "espeak",
        "festival",
        "waybar",
    ]
    .iter()
    .any(|k| combined.contains(k))
    {
        return true;
    }
    combined
        .split(|c: char| !c.is_alphanumeric())
        .any(|tok| matches!(tok, "qq" | "obs" | "element"))
}

fn is_monitor_or_loopback(props: &serde_json::Map<String, Value>) -> bool {
    if props
        .get("node.loopback")
        .and_then(|v| v.as_str())
        .is_some_and(|s| s.eq_ignore_ascii_case("true"))
        || props
            .get("stream.monitor")
            .and_then(|v| v.as_str())
            .is_some_and(|s| s.eq_ignore_ascii_case("true"))
    {
        return true;
    }
    props
        .get("media.name")
        .and_then(|v| v.as_str())
        .is_some_and(|s| s.to_ascii_lowercase().contains("peak detect"))
}

fn has_nonzero_volume(obj: &Value) -> bool {
    let Some(vol) = obj.get("volume").and_then(|v| v.as_object()) else {
        return true;
    };
    if vol.is_empty() {
        return true;
    }
    vol.values().any(|ch| {
        ch.get("value")
            .and_then(|v| v.as_u64())
            .is_some_and(|n| n > 0)
    })
}

fn parse_pactl_sinks_audibility(sinks_raw: &str) -> HashMap<u64, bool> {
    let mut map = HashMap::new();
    let Ok(Value::Array(sinks)) = serde_json::from_str::<Value>(sinks_raw) else {
        return map;
    };
    for sink in sinks {
        let Some(idx) = sink.get("index").and_then(|v| v.as_u64()) else {
            continue;
        };
        let mute = sink.get("mute").and_then(|v| v.as_bool()).unwrap_or(false);
        let state = sink.get("state").and_then(|v| v.as_str()).unwrap_or("");
        let audible = !mute && state != "SUSPENDED" && has_nonzero_volume(&sink);
        map.insert(idx, audible);
    }
    map
}

fn is_generic_stream_title(title: &str, app_name: &str) -> bool {
    let t = title.trim();
    if is_junk_title(t) || t.eq_ignore_ascii_case(app_name.trim()) {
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
        || tl.contains("peak detect")
}

#[cfg(test)]
pub fn parse_pactl_sink_inputs_json(raw: &str) -> (bool, Option<TrackInfo>) {
    parse_pactl_with_sinks(raw, None)
}

pub fn parse_pactl_with_sinks(
    sink_inputs_raw: &str,
    sinks_raw: Option<&str>,
) -> (bool, Option<TrackInfo>) {
    let Ok(Value::Array(items)) = serde_json::from_str::<Value>(sink_inputs_raw) else {
        return (false, None);
    };
    let sink_audibility = sinks_raw
        .map(parse_pactl_sinks_audibility)
        .unwrap_or_default();
    let mut active = false;
    let mut best_track: Option<TrackInfo> = None;

    for item in items {
        let corked = item
            .get("corked")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let mute = item.get("mute").and_then(|v| v.as_bool()).unwrap_or(false);
        if corked || mute || !has_nonzero_volume(&item) {
            continue;
        }
        if !sink_audibility.is_empty() {
            if let Some(sink_idx) = item.get("sink").and_then(|v| v.as_u64()) {
                if sink_audibility.get(&sink_idx) == Some(&false) {
                    continue;
                }
            }
        }
        let Some(props) = item.get("properties").and_then(|v| v.as_object()) else {
            continue;
        };
        if is_monitor_or_loopback(props) {
            continue;
        }

        let role = props
            .get("media.role")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let app_name = props
            .get("application.name")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let bin_name = props
            .get("application.process.binary")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        if !is_likely_media_stream(role, props, app_name, bin_name) {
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
                        if a.is_empty() {
                            None
                        } else {
                            Some(a.to_string())
                        }
                    });
                best_track = Some(TrackInfo {
                    title: strip_media_ext(candidate),
                    artist,
                });
            }
        }
    }

    (active, best_track)
}

fn pw_info_is_muted_or_silent(info: &serde_json::Map<String, Value>) -> bool {
    let Some(props_arr) = info
        .get("params")
        .and_then(|p| p.get("Props"))
        .and_then(|v| v.as_array())
    else {
        return false;
    };
    for p in props_arr {
        if p.get("mute").and_then(|v| v.as_bool()) == Some(true) {
            return true;
        }
        if let Some(vols) = p.get("channelVolumes").and_then(|v| v.as_array()) {
            if !vols.is_empty() && vols.iter().all(|v| v.as_f64().is_some_and(|x| x <= 0.0001)) {
                return true;
            }
        }
    }
    false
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
        if state != "running" || pw_info_is_muted_or_silent(info) {
            continue;
        }
        let Some(props) = info.get("props").and_then(|v| v.as_object()) else {
            continue;
        };
        if is_monitor_or_loopback(props) {
            continue;
        }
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
        let app_name = props
            .get("application.name")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let bin_name = props
            .get("application.process.binary")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        if !is_likely_media_stream(role, props, app_name, bin_name) {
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
                    title: strip_media_ext(candidate),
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

fn run_cmd_with_timeout(program: &str, args: &[&str], timeout: Duration) -> Option<String> {
    use std::io::Read;
    let mut child = Command::new(program)
        .env("LC_ALL", "C")
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let stdout_handle = child.stdout.take().map(|mut stdout| {
        std::thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = stdout.by_ref().take(4 * 1024 * 1024).read_to_end(&mut buf);
            buf
        })
    });
    let deadline = std::time::Instant::now() + timeout;
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break Some(s),
            Ok(None) => {
                if std::time::Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    break None;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
        }
    };
    let buf = stdout_handle.and_then(|h| h.join().ok())?;
    if status.is_some_and(|s| s.success()) {
        Some(String::from_utf8_lossy(&buf).into_owned())
    } else {
        None
    }
}

fn query_audio_streams_checked() -> (bool, Option<TrackInfo>, bool) {
    if let Some(raw) = run_cmd_with_timeout(
        "pactl",
        &["-f", "json", "list", "sink-inputs"],
        Duration::from_secs(3),
    ) {
        let sinks_raw = run_cmd_with_timeout(
            "pactl",
            &["-f", "json", "list", "sinks"],
            Duration::from_secs(3),
        );
        let (playing, track) = parse_pactl_with_sinks(&raw, sinks_raw.as_deref());
        return (playing, track, true);
    }
    if let Some(raw) = run_cmd_with_timeout("pw-dump", &[], Duration::from_secs(3)) {
        let (playing, track) = parse_pw_dump_json(&raw);
        return (playing, track, true);
    }
    (false, None, false)
}

fn query_audio_streams() -> (bool, Option<TrackInfo>) {
    let (playing, track, _) = query_audio_streams_checked();
    (playing, track)
}

pub fn spawn_mpris_listener<F>(on_change: F)
where
    F: Fn(bool, Option<TrackInfo>) + Send + Sync + 'static,
{
    let hub = Arc::new(Mutex::new(MediaHubState::default()));
    let (db_tx, db_rx) = mpsc::channel::<(bool, Option<TrackInfo>)>();
    let cb = Arc::new(move |playing: bool, track: Option<TrackInfo>| {
        let _ = db_tx.send((playing, track));
    });

    // Debounce stop transitions (1500ms grace) to avoid flicker on seek/track-switch
    std::thread::Builder::new()
        .name("hakimi-media-debounce".to_string())
        .spawn(move || {
            let mut emitted: Option<(bool, Option<TrackInfo>)> = None;
            let mut pending_stop: Option<Option<TrackInfo>> = None;
            loop {
                let evt = if pending_stop.is_some() {
                    match db_rx.recv_timeout(Duration::from_millis(1500)) {
                        Ok(v) => Some(v),
                        Err(mpsc::RecvTimeoutError::Timeout) => {
                            let tr = pending_stop.take().flatten();
                            let next = (false, tr);
                            if emitted.as_ref() != Some(&next) {
                                emitted = Some(next.clone());
                                on_change(next.0, next.1);
                            }
                            None
                        }
                        Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    }
                } else {
                    match db_rx.recv() {
                        Ok(v) => Some(v),
                        Err(_) => break,
                    }
                };
                if let Some((playing, track)) = evt {
                    if playing {
                        pending_stop = None;
                        let next = (true, track);
                        if emitted.as_ref() != Some(&next) {
                            emitted = Some(next.clone());
                            on_change(next.0, next.1);
                        }
                    } else if emitted.as_ref().is_some_and(|e| e.0) {
                        pending_stop = Some(track);
                    } else {
                        let next = (false, track);
                        if emitted.as_ref() != Some(&next) {
                            emitted = Some(next.clone());
                            on_change(next.0, next.1);
                        }
                    }
                }
            }
        })
        .ok();

    // 1. D-Bus MPRIS listener (rich track metadata + instant state, with reconnect backoff)
    let mpris_hub = hub.clone();
    let mpris_cb = cb.clone();
    std::thread::Builder::new()
        .name("hakimi-mpris".to_string())
        .spawn(move || {
            let mut backoff_secs = 2u64;
            loop {
                let Ok(conn) = Connection::session() else {
                    std::thread::sleep(Duration::from_secs(backoff_secs));
                    backoff_secs = (backoff_secs * 2).min(30);
                    continue;
                };
                let Ok(dbus) = DBusProxy::new(&conn) else {
                    std::thread::sleep(Duration::from_secs(backoff_secs));
                    backoff_secs = (backoff_secs * 2).min(30);
                    continue;
                };

                // Register match rules BEFORE enumerating names so no events are missed.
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
                    .and_then(|b| b.arg0ns("org.mpris.MediaPlayer2"))
                {
                    let _ = dbus.add_match_rule(rule2.build());
                }

                let mut players: HashMap<String, PlayerState> = HashMap::new();
                if let Ok(names) = dbus.list_names() {
                    for name in names {
                        let s = name.as_str();
                        if s.starts_with("org.mpris.MediaPlayer2.") {
                            if let Ok(bus_name) = BusName::try_from(s) {
                                if let Ok(owner) = dbus.get_name_owner(bus_name) {
                                    let st = query_player_state(&conn, owner.as_str(), s);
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
                backoff_secs = 2;

                let mut consecutive_errs = 0u32;
                let iter = MessageIterator::from(&conn);
                for msg_res in iter {
                    let msg = match msg_res {
                        Ok(m) => {
                            consecutive_errs = 0;
                            m
                        }
                        Err(_) => {
                            consecutive_errs += 1;
                            if consecutive_errs >= 16 {
                                break;
                            }
                            continue;
                        }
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
                        if let Ok((prop_iface, changed, invalidated)) =
                            msg.body()
                                .deserialize::<(String, HashMap<String, OwnedValue>, Vec<String>)>()
                        {
                            if prop_iface == "org.mpris.MediaPlayer2.Player" {
                                if !players.contains_key(&sender) {
                                    if let Ok(names) = dbus.list_names() {
                                        for name in names {
                                            let s = name.as_str();
                                            if s.starts_with("org.mpris.MediaPlayer2.") {
                                                if let Ok(bn) = BusName::try_from(s) {
                                                    if let Ok(owner) = dbus.get_name_owner(bn) {
                                                        if owner.as_str() == sender {
                                                            let st = query_player_state(
                                                                &conn, &sender, s,
                                                            );
                                                            players.insert(sender.clone(), st);
                                                            break;
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                                let Some(entry) = players.get_mut(&sender) else {
                                    continue;
                                };
                                if let Some(val) = changed.get("PlaybackStatus") {
                                    if let Ok(status) = <&str>::try_from(val) {
                                        entry.playing = status == "Playing";
                                    }
                                }
                                if let Some(val) = changed.get("Metadata") {
                                    entry.track = parse_metadata_value(val);
                                }
                                if invalidated
                                    .iter()
                                    .any(|k| k == "PlaybackStatus" || k == "Metadata")
                                {
                                    let bus_name = entry.bus_name.clone();
                                    *entry = query_player_state(&conn, &sender, &bus_name);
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
                                    let st = query_player_state(&conn, &new_owner, &name);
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

                update_hub(&mpris_hub, &*mpris_cb, |h| {
                    h.mpris_playing = false;
                    h.mpris_track = None;
                });
                std::thread::sleep(Duration::from_secs(backoff_secs));
                backoff_secs = (backoff_secs * 2).min(30);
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

            let mut fallback_backoff_secs = 2u64;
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

                let mut need_fallback_poll = true;
                if let Ok(mut child) = cmd.spawn() {
                    let started_at = std::time::Instant::now();
                    let mut saw_event = false;
                    if let Some(stdout) = child.stdout.take() {
                        let (ev_tx, ev_rx) = mpsc::channel::<()>();
                        let reader_thread = std::thread::Builder::new()
                            .name("hakimi-pactl-read".to_string())
                            .spawn(move || {
                                let reader = BufReader::new(stdout);
                                for line in reader.lines().map_while(Result::ok) {
                                    if line.contains("sink-input") || line.contains("sink ") {
                                        let _ = ev_tx.send(());
                                    }
                                }
                            });

                        while ev_rx.recv().is_ok() {
                            saw_event = true;
                            // Coalesce rapid sink-input bursts & filter sub-120ms notification dings
                            std::thread::sleep(Duration::from_millis(120));
                            while ev_rx.try_recv().is_ok() {}
                            let mut st = query_audio_streams();
                            let (already_audio, already_mpris) = {
                                let h = hub.lock().unwrap_or_else(|e| e.into_inner());
                                (h.audio_playing, h.mpris_playing)
                            };
                            if st.0 && !already_audio && !already_mpris {
                                // Confirm audio-only start to filter brief dings / UI effects
                                std::thread::sleep(Duration::from_millis(850));
                                while ev_rx.try_recv().is_ok() {}
                                st = query_audio_streams();
                            }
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
                    if saw_event || started_at.elapsed() >= Duration::from_secs(2) {
                        need_fallback_poll = false;
                    }
                }
                std::thread::sleep(Duration::from_secs(2));
                if need_fallback_poll {
                    // Fallback polling via pw-dump when pactl is unavailable or exits immediately
                    let (playing, track, ok) = query_audio_streams_checked();
                    if ok {
                        fallback_backoff_secs = 2;
                        update_hub(&hub, &*cb, |h| {
                            h.audio_playing = playing;
                            h.audio_track = track;
                        });
                    } else {
                        update_hub(&hub, &*cb, |h| {
                            h.audio_playing = false;
                            h.audio_track = None;
                        });
                        std::thread::sleep(Duration::from_secs(fallback_backoff_secs));
                        fallback_backoff_secs = (fallback_backoff_secs * 2).min(30);
                    }
                } else {
                    fallback_backoff_secs = 2;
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
                title: "Frieren EP01".to_string(),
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

    #[test]
    fn filters_silent_muted_sinks_voip_monitors_and_ranks_mpris() {
        let zero_vol = r#"[
          {
            "index": 1, "sink": 10, "corked": false, "mute": false,
            "volume": { "front-left": { "value": 0 }, "front-right": { "value": 0 } },
            "properties": { "application.name": "mpv", "media.name": "demo.mp4" }
          }
        ]"#;
        assert_eq!(parse_pactl_sink_inputs_json(zero_vol), (false, None));

        let mpv_to_muted_sink = r#"[
          {
            "index": 2, "sink": 20, "corked": false, "mute": false,
            "volume": { "front-left": { "value": 65536 } },
            "properties": { "application.name": "mpv", "media.name": "anime.mkv" }
          }
        ]"#;
        let muted_sinks = r#"[
          { "index": 20, "state": "RUNNING", "mute": true, "volume": { "front-left": { "value": 32768 } } }
        ]"#;
        assert_eq!(
            parse_pactl_with_sinks(mpv_to_muted_sink, Some(muted_sinks)),
            (false, None)
        );
        let live_sinks = r#"[
          { "index": 20, "state": "RUNNING", "mute": false, "volume": { "front-left": { "value": 32768 } } }
        ]"#;
        assert_eq!(
            parse_pactl_with_sinks(mpv_to_muted_sink, Some(live_sinks)),
            (
                true,
                Some(TrackInfo {
                    title: "anime".to_string(),
                    artist: Some("mpv".to_string()),
                })
            )
        );

        let voip_and_peak = r#"[
          {
            "index": 3, "corked": false, "mute": false,
            "properties": { "application.name": "Discord", "media.name": "Playback" }
          },
          {
            "index": 4, "corked": false, "mute": false,
            "properties": { "application.name": "pavucontrol", "media.name": "Peak detect" }
          },
          {
            "index": 5, "corked": false, "mute": false,
            "properties": { "application.name": "mpv", "stream.monitor": "true", "media.name": "loop.wav" }
          }
        ]"#;
        assert_eq!(parse_pactl_sink_inputs_json(voip_and_peak), (false, None));

        // qqmusic must NOT be filtered as "qq"
        let qqmusic = r#"[
          {
            "index": 6, "corked": false, "mute": false,
            "properties": { "application.name": "qqmusic", "media.title": "Night Song.flac" }
          }
        ]"#;
        assert_eq!(
            parse_pactl_sink_inputs_json(qqmusic),
            (
                true,
                Some(TrackInfo {
                    title: "Night Song".to_string(),
                    artist: Some("qqmusic".to_string()),
                })
            )
        );

        assert!(is_junk_title("https://example.com/video"));
        assert!(!is_junk_title("Real Song Title"));

        // Deterministic MPRIS ranking: dedicated player with title+artist beats browser tab
        let mut players = HashMap::new();
        players.insert(
            ":1.1".to_string(),
            PlayerState {
                bus_name: "org.mpris.MediaPlayer2.firefox.instance_1".to_string(),
                playing: true,
                track: Some(TrackInfo {
                    title: "Tab Video".to_string(),
                    artist: None,
                }),
            },
        );
        players.insert(
            ":1.2".to_string(),
            PlayerState {
                bus_name: "org.mpris.MediaPlayer2.spotify".to_string(),
                playing: true,
                track: Some(TrackInfo {
                    title: "Main Track".to_string(),
                    artist: Some("Composer".to_string()),
                }),
            },
        );
        assert_eq!(
            summarize_players(&players),
            (
                true,
                Some(TrackInfo {
                    title: "Main Track".to_string(),
                    artist: Some("Composer".to_string()),
                })
            )
        );
    }

    #[test]
    fn excludes_games_and_unknown_non_media_streams() {
        let game_role = r#"[
          {
            "index": 10, "corked": false, "mute": false,
            "properties": {
              "application.name": "MyGame",
              "application.process.binary": "mygame",
              "media.role": "game",
              "media.name": "Audio"
            }
          }
        ]"#;
        assert_eq!(parse_pactl_sink_inputs_json(game_role), (false, None));

        let wine_game = r#"[
          {
            "index": 11, "corked": false, "mute": false,
            "properties": {
              "application.name": "ELDEN RING",
              "application.process.binary": "wine64-preloader",
              "media.name": "eldenring.exe"
            }
          }
        ]"#;
        assert_eq!(parse_pactl_sink_inputs_json(wine_game), (false, None));

        let native_game = r#"[
          {
            "index": 12, "corked": false, "mute": false,
            "properties": {
              "application.name": "Hollow Knight",
              "application.process.binary": "HollowKnight.x86_64",
              "media.name": "FMOD Output"
            }
          }
        ]"#;
        assert_eq!(parse_pactl_sink_inputs_json(native_game), (false, None));

        let exe_bin = r#"[
          {
            "index": 13, "corked": false, "mute": false,
            "properties": {
              "application.name": "SomeWindowsGame",
              "application.process.binary": "game.exe"
            }
          }
        ]"#;
        assert_eq!(parse_pactl_sink_inputs_json(exe_bin), (false, None));

        let unknown_music_role = r#"[
          {
            "index": 14, "corked": false, "mute": false,
            "properties": {
              "application.name": "CustomAudioPlayer",
              "application.process.binary": "customplayer",
              "media.role": "music",
              "media.title": "Night Breeze.ogg"
            }
          }
        ]"#;
        assert_eq!(
            parse_pactl_sink_inputs_json(unknown_music_role),
            (
                true,
                Some(TrackInfo {
                    title: "Night Breeze".to_string(),
                    artist: Some("CustomAudioPlayer".to_string()),
                })
            )
        );

        let pw_game_and_mpv = r#"[
          {
            "info": {
              "state": "running",
              "props": {
                "media.class": "Stream/Output/Audio",
                "application.name": "Balatro",
                "application.process.binary": "wine64-preloader",
                "media.name": "balatro.exe"
              }
            }
          }
        ]"#;
        assert_eq!(parse_pw_dump_json(pw_game_and_mpv), (false, None));

        let pw_mpv = r#"[
          {
            "info": {
              "state": "running",
              "props": {
                "media.class": "Stream/Output/Audio",
                "application.name": "mpv",
                "application.process.binary": "mpv",
                "media.name": "Concert.mp4"
              }
            }
          }
        ]"#;
        assert_eq!(
            parse_pw_dump_json(pw_mpv),
            (
                true,
                Some(TrackInfo {
                    title: "Concert".to_string(),
                    artist: Some("mpv".to_string()),
                })
            )
        );
    }
}
