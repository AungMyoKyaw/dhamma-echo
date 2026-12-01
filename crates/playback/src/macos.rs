use std::{
    path::Path,
    sync::Mutex,
    time::{Duration, Instant},
};

use objc2::{AnyThread, MainThreadMarker, rc::Retained, runtime::AnyObject};
use objc2_av_foundation::{
    AVPlayer, AVPlayerItem, AVPlayerItemOutput, AVPlayerItemStatus, AVPlayerItemVideoOutput,
    AVPlayerTimeControlStatus,
};
use objc2_core_foundation::CFRetained;
use objc2_core_media::CMTime;
use objc2_core_video::{CVBuffer, kCVPixelFormatType_420YpCbCr8BiPlanarFullRange};
use objc2_foundation::{NSDictionary, NSNumber, NSString, NSURL};
use url::Url;

use crate::{PlaybackError, PlaybackEvent, PlaybackSnapshot, VideoFrame};

const SLOW_CONNECT_THRESHOLD: Duration = Duration::from_secs(7);
const CANDIDATE_TIMEOUT: Duration = Duration::from_secs(30);
const PREFERRED_FORWARD_BUFFER_SECS: f64 = 4.0;

static PREFERRED_HOST: Mutex<Option<String>> = Mutex::new(None);

pub struct Playback {
    player: Retained<AVPlayer>,
    candidates: Vec<Url>,
    candidate_index: usize,
    is_local: bool,
    is_video: bool,
    rate: f32,
    volume: f32,
    muted: bool,
    pending_seek: Option<f64>,
    requested_play: bool,
    emitted_end: bool,
    candidate_load_started_at: Option<Instant>,
    overall_load_started_at: Option<Instant>,
    video_output: Option<Retained<AVPlayerItemVideoOutput>>,
    latest_frame: Option<CFRetained<CVBuffer>>,
}

impl Playback {
    pub fn open_remote(
        candidates: Vec<Url>,
        position: f64,
        rate: f32,
        is_video: bool,
    ) -> Option<Self> {
        let preferred_host = PREFERRED_HOST.lock().ok().and_then(|guard| guard.clone());
        let candidates = crate::prioritize_candidates(candidates, preferred_host.as_deref());
        let first = candidates.first()?;
        let ns_url = NSURL::URLWithString(&NSString::from_str(first.as_str()))?;
        Self::open_nsurl(&ns_url, candidates, false, position, rate, is_video)
    }

    pub fn open_local(path: &Path, position: f64, rate: f32, is_video: bool) -> Option<Self> {
        let ns_path = NSString::from_str(&path.to_string_lossy());
        let ns_url = NSURL::fileURLWithPath(&ns_path);
        Self::open_nsurl(&ns_url, Vec::new(), true, position, rate, is_video)
    }

    fn open_nsurl(
        url: &NSURL,
        candidates: Vec<Url>,
        is_local: bool,
        position: f64,
        rate: f32,
        is_video: bool,
    ) -> Option<Self> {
        let main = MainThreadMarker::new()?;
        let item = unsafe { AVPlayerItem::playerItemWithURL(url, main) };
        if !is_local {
            unsafe { item.setPreferredForwardBufferDuration(PREFERRED_FORWARD_BUFFER_SECS) };
        }
        let video_output = if is_video {
            attach_video_output(&item)
        } else {
            None
        };
        let player = unsafe { AVPlayer::playerWithPlayerItem(Some(&item), main) };
        let now = Instant::now();
        Some(Self {
            player,
            candidates,
            candidate_index: 0,
            is_local,
            is_video,
            rate: rate.clamp(0.75, 2.0),
            volume: 1.0,
            muted: false,
            pending_seek: (position > 0.0).then_some(position),
            requested_play: false,
            emitted_end: false,
            candidate_load_started_at: Some(now),
            overall_load_started_at: Some(now),
            video_output,
            latest_frame: None,
        })
    }

    pub fn play(&mut self) {
        self.requested_play = true;
        self.emitted_end = false;
        let now = Instant::now();
        if self.candidate_load_started_at.is_none() {
            self.candidate_load_started_at = Some(now);
        }
        if self.overall_load_started_at.is_none() {
            self.overall_load_started_at = Some(now);
        }
        if self.pending_seek.is_none() {
            unsafe { self.player.setRate(self.rate) };
        }
    }

    pub fn pause(&mut self) {
        self.requested_play = false;
        unsafe { self.player.pause() };
    }

    pub fn wants_playback(&self) -> bool {
        self.requested_play
    }

    pub fn set_rate(&mut self, rate: f32) {
        self.rate = rate.clamp(0.75, 2.0);
        if self.requested_play && self.pending_seek.is_none() {
            unsafe { self.player.setRate(self.rate) };
        }
    }

    pub fn set_volume(&mut self, volume: f32) {
        self.volume = volume.clamp(0.0, 1.0);
        unsafe { self.player.setVolume(self.volume) };
    }

    pub fn set_muted(&mut self, muted: bool) {
        self.muted = muted;
        unsafe { self.player.setMuted(self.muted) };
    }

    pub fn seek(&mut self, position: f64) {
        self.emitted_end = false;
        self.pending_seek = Some(position.max(0.0));
        self.apply_seek();
    }

    pub fn stop(&mut self) {
        self.abort_current_item();
    }

    fn abort_current_item(&mut self) {
        self.requested_play = false;
        self.candidate_load_started_at = None;
        self.overall_load_started_at = None;
        unsafe {
            self.player.pause();
            self.player.replaceCurrentItemWithPlayerItem(None);
        }
        self.video_output = None;
        self.latest_frame = None;
    }

    pub fn latest_video_frame(&self) -> Option<VideoFrame> {
        self.latest_frame.clone()
    }

    pub fn poll(&mut self) -> Vec<PlaybackEvent> {
        let mut events = Vec::new();
        let Some(item) = (unsafe { self.player.currentItem() }) else {
            return events;
        };

        let status = unsafe { item.status() };
        if status == AVPlayerItemStatus::Failed {
            if self.try_next_candidate() {
                return events;
            }
            let message = unsafe { item.error() }
                .map(|e| e.localizedDescription().to_string())
                .unwrap_or_else(|| "Playback failed".to_string());
            self.abort_current_item();
            events.push(PlaybackEvent::Failed(PlaybackError::Backend(message)));
            return events;
        }

        if status == AVPlayerItemStatus::Unknown
            && !self.is_local
            && self
                .candidate_load_started_at
                .map(|t| t.elapsed() >= CANDIDATE_TIMEOUT)
                .unwrap_or(false)
        {
            if self.try_next_candidate() {
                return events;
            }
            self.abort_current_item();
            events.push(PlaybackEvent::Failed(PlaybackError::TimedOut));
            return events;
        }

        if status == AVPlayerItemStatus::ReadyToPlay {
            self.candidate_load_started_at = None;
            self.overall_load_started_at = None;
            if !self.is_local
                && let Some(host) = self
                    .candidates
                    .get(self.candidate_index)
                    .and_then(|u| u.host_str())
                    .map(|h| h.to_ascii_lowercase())
                && let Ok(mut guard) = PREFERRED_HOST.lock()
            {
                *guard = Some(host);
            }
            if self.pending_seek.is_some() {
                self.apply_seek();
            }
            if self.requested_play {
                let current_rate = unsafe { self.player.rate() };
                if (current_rate - self.rate).abs() > 0.01 {
                    unsafe { self.player.setRate(self.rate) };
                }
            }
        }

        let position = cmtime_seconds(unsafe { item.currentTime() })
            .unwrap_or(0.0)
            .max(0.0);
        let duration = cmtime_seconds(unsafe { item.duration() })
            .unwrap_or(0.0)
            .max(0.0);
        let time_status = unsafe { self.player.timeControlStatus() };
        let is_playing = time_status == AVPlayerTimeControlStatus::Playing;
        let is_buffering = self.requested_play
            && (status == AVPlayerItemStatus::Unknown
                || time_status == AVPlayerTimeControlStatus::WaitingToPlayAtSpecifiedRate);
        let is_connecting_slowly = !self.is_local
            && self.requested_play
            && status == AVPlayerItemStatus::Unknown
            && self
                .overall_load_started_at
                .map(|t| t.elapsed() >= SLOW_CONNECT_THRESHOLD)
                .unwrap_or(false);

        if self.is_video {
            self.capture_video_frame(&item);
        }

        events.push(PlaybackEvent::Progress(PlaybackSnapshot {
            is_playing,
            is_buffering,
            is_connecting_slowly,
            position,
            duration,
        }));

        if !self.emitted_end
            && self.requested_play
            && duration > 1.0
            && position >= (duration - 0.35)
            && !is_playing
        {
            self.emitted_end = true;
            self.requested_play = false;
            events.push(PlaybackEvent::Ended);
        }

        events
    }

    fn apply_seek(&mut self) {
        let Some(target) = self.pending_seek else {
            return;
        };
        let Some(item) = (unsafe { self.player.currentItem() }) else {
            return;
        };
        if unsafe { item.status() } != AVPlayerItemStatus::ReadyToPlay {
            return;
        }
        let cm = unsafe { CMTime::with_seconds(target, 600) };
        unsafe { self.player.seekToTime(cm) };
        self.pending_seek = None;
        if self.requested_play {
            unsafe { self.player.setRate(self.rate) };
        }
    }

    fn try_next_candidate(&mut self) -> bool {
        if self.is_local || self.candidate_index + 1 >= self.candidates.len() {
            return false;
        }
        let Some(main) = MainThreadMarker::new() else {
            return false;
        };
        self.candidate_index += 1;
        let Some(url) = self.candidates.get(self.candidate_index) else {
            return false;
        };
        let Some(ns_url) = NSURL::URLWithString(&NSString::from_str(url.as_str())) else {
            return false;
        };
        let item = unsafe { AVPlayerItem::playerItemWithURL(&ns_url, main) };
        if !self.is_local {
            unsafe { item.setPreferredForwardBufferDuration(PREFERRED_FORWARD_BUFFER_SECS) };
        }
        self.video_output = if self.is_video {
            attach_video_output(&item)
        } else {
            None
        };
        unsafe { self.player.replaceCurrentItemWithPlayerItem(Some(&item)) };
        self.candidate_load_started_at = Some(Instant::now());
        if self.requested_play {
            unsafe { self.player.setRate(self.rate) };
        }
        true
    }

    fn capture_video_frame(&mut self, item: &AVPlayerItem) {
        let Some(output) = self.video_output.as_ref() else {
            return;
        };
        let time = unsafe { item.currentTime() };
        if !unsafe { output.hasNewPixelBufferForItemTime(time) } {
            return;
        }
        if let Some(buffer) = unsafe {
            output.copyPixelBufferForItemTime_itemTimeForDisplay(time, std::ptr::null_mut())
        } {
            self.latest_frame = Some(buffer.into());
        }
    }
}

fn attach_video_output(item: &AVPlayerItem) -> Option<Retained<AVPlayerItemVideoOutput>> {
    let key = NSString::from_str("PixelFormatType");
    let val = NSNumber::new_u32(kCVPixelFormatType_420YpCbCr8BiPlanarFullRange);
    let attrs: Retained<NSDictionary<NSString, AnyObject>> =
        NSDictionary::from_slices(&[&*key], &[val.as_ref()]);
    let output = unsafe {
        AVPlayerItemVideoOutput::initWithPixelBufferAttributes(
            AVPlayerItemVideoOutput::alloc(),
            Some(&attrs),
        )
    };
    let base_output: &AVPlayerItemOutput = &output;
    unsafe { item.addOutput(base_output) };
    Some(output)
}

fn cmtime_seconds(time: CMTime) -> Option<f64> {
    let secs = unsafe { time.seconds() };
    (secs.is_finite() && secs >= 0.0).then_some(secs)
}
