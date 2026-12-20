use crate::platform::TrackInfo;
use std::time::Duration;
use windows::core::Interface;
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus,
};
use windows::Win32::Media::Audio::Endpoints::{IAudioEndpointVolume, IAudioMeterInformation};
use windows::Win32::Media::Audio::{
    eConsole, eRender, AudioSessionStateActive, IAudioSessionControl2, IAudioSessionManager2,
    IMMDeviceEnumerator, ISimpleAudioVolume, MMDeviceEnumerator,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED,
};

fn is_junk_title(title: &str) -> bool {
    let tl = title.trim().to_ascii_lowercase();
    tl.is_empty()
        || tl.starts_with("http://")
        || tl.starts_with("https://")
        || tl.starts_with("blob:")
        || tl.starts_with("about:")
}

fn read_session_track(
    session: &windows::Media::Control::GlobalSystemMediaTransportControlsSession,
) -> Option<TrackInfo> {
    session
        .TryGetMediaPropertiesAsync()
        .and_then(|op| op.get())
        .ok()
        .and_then(|props| {
            let title = props.Title().ok()?.to_string();
            let title = title.trim().to_string();
            if is_junk_title(&title) {
                return None;
            }
            let artist = props
                .Artist()
                .ok()
                .map(|a| a.to_string().trim().to_string())
                .filter(|s| !s.is_empty());
            Some(TrackInfo { title, artist })
        })
}

fn query_smtc_state() -> (bool, Option<TrackInfo>) {
    let Ok(op) = GlobalSystemMediaTransportControlsSessionManager::RequestAsync() else {
        return (false, None);
    };
    let Ok(mgr) = op.get() else {
        return (false, None);
    };

    struct RankedSession {
        score: (bool, bool, bool),
        source_id: String,
        track: Option<TrackInfo>,
    }
    let mut best: Option<RankedSession> = None;
    if let Ok(sessions) = mgr.GetSessions() {
        for session in sessions {
            let playing = session
                .GetPlaybackInfo()
                .and_then(|info| info.PlaybackStatus())
                .is_ok_and(|s| {
                    s == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing
                });
            if !playing {
                continue;
            }
            let track = read_session_track(&session);
            let has_title = track.is_some();
            let has_both = track
                .as_ref()
                .is_some_and(|t| t.artist.as_deref().is_some_and(|a| !a.is_empty()));
            let source_id = session
                .SourceAppUserModelId()
                .map(|s| s.to_string().to_ascii_lowercase())
                .unwrap_or_default();
            let is_dedicated_player = !source_id.contains("chrome")
                && !source_id.contains("msedge")
                && !source_id.contains("firefox")
                && !source_id.contains("brave")
                && !source_id.contains("opera");
            let score = (is_dedicated_player, has_both, has_title);
            let replace = match &best {
                None => true,
                Some(cur) => {
                    score > cur.score
                        || (score == cur.score && source_id.as_str() < cur.source_id.as_str())
                }
            };
            if replace {
                best = Some(RankedSession {
                    score,
                    source_id,
                    track,
                });
            }
        }
        if let Some(b) = best {
            return (true, b.track);
        }
        return (false, None);
    }

    let Ok(session) = mgr.GetCurrentSession() else {
        return (false, None);
    };
    let playing = session
        .GetPlaybackInfo()
        .and_then(|info| info.PlaybackStatus())
        .is_ok_and(|s| s == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing);
    let track = if playing {
        read_session_track(&session)
    } else {
        None
    };
    (playing, track)
}

fn extract_exe_stem_from_session_id(session_id: &str) -> Option<String> {
    let after_pipe = session_id.split('|').nth(1).unwrap_or(session_id);
    let before_pct = after_pipe.split('%').next().unwrap_or(after_pipe);
    let base = before_pct.rsplit(['\\', '/']).next()?.trim();
    if base.is_empty() {
        return None;
    }
    let lower = base.to_ascii_lowercase();
    let stem = lower.strip_suffix(".exe").unwrap_or(&lower);
    if stem.is_empty() {
        None
    } else {
        Some(stem.to_string())
    }
}

fn is_known_windows_media_exe(stem: &str) -> bool {
    matches!(
        stem,
        "mpv"
            | "mpvnet"
            | "vlc"
            | "potplayermini"
            | "potplayermini64"
            | "potplayer"
            | "potplayer64"
            | "mpc-hc"
            | "mpc-hc64"
            | "mpc-be"
            | "mpc-be64"
            | "foobar2000"
            | "musicbee"
            | "aimp"
            | "aimp3"
            | "winamp"
            | "itunes"
            | "spotify"
            | "cloudmusic"
            | "qqmusic"
            | "kugou"
            | "kuwo"
            | "yesplaymusic"
            | "lx-music-desktop"
            | "applemusic"
            | "cider"
            | "kodi"
            | "wmplayer"
            | "video.ui"
            | "music.ui"
            | "microsoft.media.player"
            | "ffplay"
            | "mplayer"
            | "smplayer"
            | "jellyfinmediaplayer"
            | "plex"
            | "plexamp"
            | "bilibili"
            | "wiliwili"
            | "tidal"
            | "deezer"
            | "audacious"
            | "strawberry"
            | "deadbeef"
            | "dopamine"
            | "mediamonkey"
            | "jriver"
            | "chrome"
            | "msedge"
            | "firefox"
            | "brave"
            | "vivaldi"
            | "opera"
            | "zen"
            | "floorp"
            | "waterfox"
            | "arc"
            | "chromium"
            | "librewolf"
            | "thorium"
            | "yandex"
    )
}

unsafe fn query_wasapi_active_audio() -> bool {
    let hr = CoInitializeEx(None, COINIT_MULTITHREADED);
    let need_uninit = hr.is_ok();
    let result = (|| -> windows::core::Result<bool> {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let device = enumerator.GetDefaultAudioEndpoint(eRender, eConsole)?;

        // Check endpoint mute and master volume
        if let Ok(ep_vol) = device.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) {
            if ep_vol.GetMute().is_ok_and(|m| m.as_bool()) {
                return Ok(false);
            }
            if ep_vol
                .GetMasterVolumeLevelScalar()
                .is_ok_and(|v| v <= 0.001)
            {
                return Ok(false);
            }
        }

        let mgr: IAudioSessionManager2 = device.Activate(CLSCTX_ALL, None)?;
        let sessions = mgr.GetSessionEnumerator()?;
        let count = sessions.GetCount()?;
        for i in 0..count {
            let Ok(ctrl) = sessions.GetSession(i) else {
                continue;
            };
            let Ok(state) = ctrl.GetState() else {
                continue;
            };
            if state != AudioSessionStateActive {
                continue;
            }
            let Ok(ctrl2) = ctrl.cast::<IAudioSessionControl2>() else {
                continue;
            };
            if ctrl2.IsSystemSoundsSession().0 == 0 {
                continue;
            }
            let Ok(pwstr) = ctrl2.GetSessionIdentifier() else {
                continue;
            };
            let sess_id = pwstr.to_string().ok();
            windows::Win32::System::Com::CoTaskMemFree(Some(pwstr.0 as *const std::ffi::c_void));
            let is_media = sess_id
                .as_deref()
                .and_then(extract_exe_stem_from_session_id)
                .is_some_and(|stem| is_known_windows_media_exe(&stem));
            if !is_media {
                continue;
            }
            if let Ok(vol) = ctrl.cast::<ISimpleAudioVolume>() {
                if vol.GetMute().is_ok_and(|m| m.as_bool()) {
                    continue;
                }
                if vol.GetMasterVolume().is_ok_and(|v| v <= 0.001) {
                    continue;
                }
            }
            // Filter out silent active sessions (e.g. idle Chrome/Discord/Electron)
            if let Ok(meter) = ctrl.cast::<IAudioMeterInformation>() {
                if meter.GetPeakValue().unwrap_or(0.0) <= 0.001 {
                    continue;
                }
            }
            return Ok(true);
        }
        Ok(false)
    })();
    if need_uninit {
        CoUninitialize();
    }
    result.unwrap_or(false)
}

pub fn spawn_media_listener<F>(on_change: F)
where
    F: Fn(bool, Option<TrackInfo>) + Send + 'static,
{
    std::thread::Builder::new()
        .name("hakimi-win-media".to_string())
        .spawn(move || {
            let mut last: (bool, Option<TrackInfo>) = (false, None);
            let mut wasapi_streak: u8 = 0;
            let mut stop_miss_streak: u8 = 0;
            loop {
                let (smtc_playing, track) = query_smtc_state();
                let raw_active = if smtc_playing {
                    wasapi_streak = 0;
                    true
                } else {
                    let wa = unsafe { query_wasapi_active_audio() };
                    if wa {
                        wasapi_streak = wasapi_streak.saturating_add(1);
                        // Require 2 consecutive polls (~2s) or confirm after 700ms for WASAPI-only start
                        if wasapi_streak >= 2 {
                            true
                        } else {
                            std::thread::sleep(Duration::from_millis(700));
                            let confirm = unsafe { query_wasapi_active_audio() };
                            if confirm {
                                wasapi_streak = 2;
                                true
                            } else {
                                wasapi_streak = 0;
                                false
                            }
                        }
                    } else {
                        wasapi_streak = 0;
                        false
                    }
                };

                let emit = if raw_active {
                    stop_miss_streak = 0;
                    Some((true, track))
                } else if last.0 {
                    stop_miss_streak = stop_miss_streak.saturating_add(1);
                    if stop_miss_streak >= 2 {
                        stop_miss_streak = 0;
                        Some((false, None))
                    } else {
                        None
                    }
                } else {
                    stop_miss_streak = 0;
                    Some((false, None))
                };

                if let Some(cur) = emit {
                    if cur != last {
                        last = cur.clone();
                        on_change(cur.0, cur.1);
                    }
                }
                std::thread::sleep(Duration::from_secs(2));
            }
        })
        .ok();
}
