//! Lightweight on-demand Windows SMTC (`GlobalSystemMediaTransportControls`) reader & controller
//! for taskbar hover previews. Zero background polling — queried only when a preview opens.

use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession,
    GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct MediaInfo {
    pub(super) source_aumid: String,
    pub(super) is_playing: bool,
    pub(super) can_prev: bool,
    pub(super) can_stop: bool,
    pub(super) can_play_pause: bool,
    pub(super) can_next: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum MediaAction {
    Prev,
    Stop,
    PlayPause,
    Next,
}

const BROWSER_STEMS: &[&str] = &[
    "msedge", "chrome", "brave", "firefox", "opera", "vivaldi", "arc", "chromium",
];

fn is_browser_stem(stem: Option<&str>) -> bool {
    stem.is_some_and(|st| BROWSER_STEMS.iter().any(|b| st.eq_ignore_ascii_case(b)))
}

fn matches_app_id(session_aumid: &str, app_id: Option<&str>, exe_stem: Option<&str>) -> bool {
    let s = session_aumid.to_ascii_lowercase();
    if s.is_empty() {
        return false;
    }
    if let Some(id) = app_id {
        let a = id.to_ascii_lowercase();
        if s == a {
            return true;
        }
        if !is_browser_stem(exe_stem) && (s.contains(&a) || a.contains(&s)) {
            return true;
        }
        if is_browser_stem(exe_stem)
            && let (Some(sb), Some(ab)) = (s.split('.').next(), a.split('.').next())
            && sb.len() >= 4
            && sb == ab
        {
            return true;
        }
    }
    if let Some(stem) = exe_stem {
        let st = stem.to_ascii_lowercase();
        if st.len() >= 3 && s.contains(&st) {
            return true;
        }
    }
    false
}

/// For browsers (where multiple windows/profiles can share one SMTC source AUMID),
/// require the playing track/tab title to appear in one of the hovered window group's titles.
pub(super) fn title_matches_group(session_title: &str, window_titles: &[String]) -> bool {
    let needle = session_title.trim().to_ascii_lowercase();
    if needle.chars().count() < 3 {
        return false;
    }
    // Check either the full title or the core title without unread badge prefixes like "(1) ".
    let stripped = needle
        .strip_prefix('(')
        .and_then(|rest| rest.split_once(')'))
        .map(|(_, after)| after.trim())
        .filter(|s| s.chars().count() >= 3)
        .unwrap_or(needle.as_str());
    window_titles.iter().any(|wt| {
        let hay = wt.to_ascii_lowercase();
        hay.contains(&needle) || hay.contains(stripped)
    })
}

fn find_matching_session(
    app_id: Option<&str>,
    exe_stem: Option<&str>,
    window_titles: &[String],
) -> Option<(GlobalSystemMediaTransportControlsSession, String, bool)> {
    let op = GlobalSystemMediaTransportControlsSessionManager::RequestAsync().ok()?;
    let mgr = op.join().ok()?;
    let sessions = mgr.GetSessions().ok()?;
    let count = sessions.Size().ok()?;
    let browser = is_browser_stem(exe_stem);
    let mut fallback = None;

    for i in 0..count {
        let Ok(session) = sessions.GetAt(i) else {
            continue;
        };
        let aumid = session
            .SourceAppUserModelId()
            .map(|h| h.to_string_lossy())
            .unwrap_or_default();
        if !matches_app_id(&aumid, app_id, exe_stem) {
            continue;
        }
        let Ok(pb) = session.GetPlaybackInfo() else {
            continue;
        };
        let Ok(status) = pb.PlaybackStatus() else {
            continue;
        };
        if status == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Closed
            || status == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Stopped
        {
            continue;
        }

        let exact_profile_match = app_id.is_some_and(|id| aumid.eq_ignore_ascii_case(id));
        if browser && !exact_profile_match {
            let title = session
                .TryGetMediaPropertiesAsync()
                .ok()
                .and_then(|o| o.join().ok())
                .and_then(|p| p.Title().ok())
                .map(|h| h.to_string_lossy())
                .unwrap_or_default();
            if !title_matches_group(&title, window_titles) {
                continue;
            }
        } else if browser && window_titles.len() > 1 {
            let title = session
                .TryGetMediaPropertiesAsync()
                .ok()
                .and_then(|o| o.join().ok())
                .and_then(|p| p.Title().ok())
                .map(|h| h.to_string_lossy())
                .unwrap_or_default();
            if !title.trim().is_empty() && !title_matches_group(&title, window_titles) {
                continue;
            }
        }

        let is_playing = status == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;
        if is_playing {
            return Some((session, aumid, true));
        }
        if fallback.is_none() {
            fallback = Some((session, aumid, false));
        }
    }
    fallback
}

/// Queries an active/paused media session for the hovered app. Call on a background thread.
pub(super) fn query_media_for_app(
    app_id: Option<&str>,
    exe_stem: Option<&str>,
    window_titles: &[String],
) -> Option<MediaInfo> {
    if app_id.is_none() && exe_stem.is_none() {
        return None;
    }
    let (session, source_aumid, is_playing) =
        find_matching_session(app_id, exe_stem, window_titles)?;
    let controls = session.GetPlaybackInfo().ok()?.Controls().ok()?;
    let can_prev = controls.IsPreviousEnabled().unwrap_or(false);
    let can_stop = controls.IsStopEnabled().unwrap_or(false);
    let can_play_pause = controls.IsPlayPauseToggleEnabled().unwrap_or(true);
    let can_next = controls.IsNextEnabled().unwrap_or(false);

    Some(MediaInfo {
        source_aumid,
        is_playing,
        can_prev,
        can_stop,
        can_play_pause,
        can_next,
    })
}

pub(super) fn trigger_media_action(source_aumid: &str, action: MediaAction) -> bool {
    let Ok(op) = GlobalSystemMediaTransportControlsSessionManager::RequestAsync() else {
        return false;
    };
    let Ok(mgr) = op.join() else {
        return false;
    };
    let Ok(sessions) = mgr.GetSessions() else {
        return false;
    };
    let Ok(count) = sessions.Size() else {
        return false;
    };
    for i in 0..count {
        let Ok(session) = sessions.GetAt(i) else {
            continue;
        };
        let aumid = session
            .SourceAppUserModelId()
            .map(|h| h.to_string_lossy())
            .unwrap_or_default();
        if !aumid.eq_ignore_ascii_case(source_aumid) {
            continue;
        }
        return match action {
            MediaAction::Prev => session
                .TrySkipPreviousAsync()
                .ok()
                .and_then(|o| o.join().ok())
                .unwrap_or(false),
            MediaAction::Stop => session
                .TryStopAsync()
                .ok()
                .and_then(|o| o.join().ok())
                .unwrap_or(false),
            MediaAction::PlayPause => session
                .TryTogglePlayPauseAsync()
                .ok()
                .and_then(|o| o.join().ok())
                .unwrap_or(false),
            MediaAction::Next => session
                .TrySkipNextAsync()
                .ok()
                .and_then(|o| o.join().ok())
                .unwrap_or(false),
        };
    }
    false
}
