use crate::platform::TrackInfo;
use std::time::Duration;
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus,
};
use windows::Win32::Media::Audio::{
    AudioSessionStateActive, IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator,
    ISimpleAudioVolume, MMDeviceEnumerator, eConsole, eRender,
};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};
use windows::core::Interface;

fn query_smtc_state() -> (bool, Option<TrackInfo>) {
    let Ok(op) = GlobalSystemMediaTransportControlsSessionManager::RequestAsync() else {
        return (false, None);
    };
    let Ok(mgr) = op.get() else {
        return (false, None);
    };
    let Ok(session) = mgr.GetCurrentSession() else {
        return (false, None);
    };
    let playing = session
        .GetPlaybackInfo()
        .and_then(|info| info.PlaybackStatus())
        .is_ok_and(|s| s == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing);

    let track = if playing {
        session
            .TryGetMediaPropertiesAsync()
            .and_then(|op| op.get())
            .ok()
            .and_then(|props| {
                let title = props.Title().ok()?.to_string();
                let title = title.trim().to_string();
                if title.is_empty() {
                    return None;
                }
                let artist = props
                    .Artist()
                    .ok()
                    .map(|a| a.to_string().trim().to_string())
                    .filter(|s| !s.is_empty());
                Some(TrackInfo { title, artist })
            })
    } else {
        None
    };

    (playing, track)
}

unsafe fn query_wasapi_active_audio() -> bool {
    let hr = CoInitializeEx(None, COINIT_MULTITHREADED);
    let need_uninit = hr.is_ok();
    let result = (|| -> windows::core::Result<bool> {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let device = enumerator.GetDefaultAudioEndpoint(eRender, eConsole)?;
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
            if let Ok(ctrl2) = ctrl.cast::<IAudioSessionControl2>() {
                if ctrl2.IsSystemSoundsSession().is_ok() {
                    continue;
                }
            }
            if let Ok(vol) = ctrl.cast::<ISimpleAudioVolume>() {
                if vol.GetMute().is_ok_and(|m| m.as_bool()) {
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
            let mut last = (false, None);
            loop {
                let (smtc_playing, track) = query_smtc_state();
                let wasapi_active = if smtc_playing {
                    true
                } else {
                    unsafe { query_wasapi_active_audio() }
                };
                let cur = (smtc_playing || wasapi_active, track);
                if cur != last {
                    last = cur.clone();
                    on_change(cur.0, cur.1);
                }
                std::thread::sleep(Duration::from_secs(2));
            }
        })
        .ok();
}
