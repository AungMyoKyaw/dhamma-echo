use url::Url;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(not(target_os = "macos"))]
mod portable;

#[cfg(target_os = "macos")]
pub use macos::Playback;
#[cfg(not(target_os = "macos"))]
pub use portable::Playback;

#[cfg(target_os = "macos")]
pub type VideoFrame = objc2_core_foundation::CFRetained<objc2_core_video::CVBuffer>;

#[cfg(not(target_os = "macos"))]
#[derive(Clone)]
pub struct VideoFrame {
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlaybackError {
    TimedOut,
    Backend(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlaybackSnapshot {
    pub is_playing: bool,
    pub is_buffering: bool,
    pub is_connecting_slowly: bool,
    pub position: f64,
    pub duration: f64,
}

#[derive(Debug, Clone)]
pub enum PlaybackEvent {
    Progress(PlaybackSnapshot),
    Ended,
    Failed(PlaybackError),
}

/// Reorders candidate URLs so any matching `preferred_host` (case-insensitive)
/// appear first, preserving the relative order of all other candidates.
pub fn prioritize_candidates(candidates: Vec<Url>, preferred_host: Option<&str>) -> Vec<Url> {
    let Some(preferred) = preferred_host.filter(|h| !h.is_empty()) else {
        return candidates;
    };
    let mut matching = Vec::with_capacity(candidates.len());
    let mut rest = Vec::with_capacity(candidates.len());
    for url in candidates {
        if url
            .host_str()
            .is_some_and(|h| h.eq_ignore_ascii_case(preferred))
        {
            matching.push(url);
        } else {
            rest.push(url);
        }
    }
    matching.extend(rest);
    matching
}

#[cfg(test)]
mod tests {
    use super::*;

    fn urls(raw: &[&str]) -> Vec<Url> {
        raw.iter().map(|s| Url::parse(s).unwrap()).collect()
    }

    #[test]
    fn prioritize_candidates_moves_preferred_host_first() {
        let input = urls(&[
            "https://www.dhammadownload.com/a.mp3",
            "https://dhammadownload.com/a.mp3",
        ]);
        let out = prioritize_candidates(input, Some("dhammadownload.com"));
        assert_eq!(
            out,
            urls(&[
                "https://dhammadownload.com/a.mp3",
                "https://www.dhammadownload.com/a.mp3",
            ])
        );
    }

    #[test]
    fn prioritize_candidates_is_case_insensitive() {
        let input = urls(&[
            "https://www.dhammadownload.com/a.mp3",
            "https://dhammadownload.com/a.mp3",
        ]);
        let out = prioritize_candidates(input, Some("DHAMMADOWNLOAD.COM"));
        assert_eq!(out[0].host_str(), Some("dhammadownload.com"));
    }

    #[test]
    fn prioritize_candidates_handles_absent_or_none_and_empty() {
        let input = urls(&[
            "https://www.dhammadownload.com/a.mp3",
            "https://dhammadownload.com/a.mp3",
        ]);
        assert_eq!(prioritize_candidates(input.clone(), None), input);
        assert_eq!(
            prioritize_candidates(input.clone(), Some("other.example.org")),
            input
        );
        assert_eq!(
            prioritize_candidates(Vec::new(), Some("dhammadownload.com")),
            Vec::new()
        );
    }
}
