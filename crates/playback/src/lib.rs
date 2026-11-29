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

#[derive(Debug, Clone, PartialEq)]
pub struct PlaybackSnapshot {
    pub is_playing: bool,
    pub is_buffering: bool,
    pub position: f64,
    pub duration: f64,
}

#[derive(Debug, Clone)]
pub enum PlaybackEvent {
    Progress(PlaybackSnapshot),
    Ended,
    Failed(String),
}
