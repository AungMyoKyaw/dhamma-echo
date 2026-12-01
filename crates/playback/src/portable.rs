use std::{
    fs::File,
    io::BufReader,
    path::Path,
    sync::{Arc, Mutex},
    time::Duration,
};

use rodio::{Decoder, OutputStream, Sink, Source};
use url::Url;

use crate::{PlaybackError, PlaybackEvent, PlaybackSnapshot, VideoFrame};

pub struct Playback {
    _stream: Option<OutputStream>,
    sink: Option<Sink>,
    rate: f32,
    volume: f32,
    muted: bool,
    position: f64,
    duration: f64,
    requested_play: bool,
    emitted_end: bool,
    error: Arc<Mutex<Option<String>>>,
}

impl Playback {
    pub fn open_remote(
        _candidates: Vec<Url>,
        position: f64,
        rate: f32,
        _is_video: bool,
    ) -> Option<Self> {
        let (stream, handle) = OutputStream::try_default().ok()?;
        let sink = Sink::try_new(&handle).ok()?;
        sink.set_speed(rate.clamp(0.75, 2.0));
        sink.pause();
        Some(Self {
            _stream: Some(stream),
            sink: Some(sink),
            rate: rate.clamp(0.75, 2.0),
            volume: 1.0,
            muted: false,
            position: position.max(0.0),
            duration: 0.0,
            requested_play: false,
            emitted_end: false,
            error: Arc::new(Mutex::new(None)),
        })
    }

    pub fn open_local(path: &Path, position: f64, rate: f32, _is_video: bool) -> Option<Self> {
        let (stream, handle) = OutputStream::try_default().ok()?;
        let sink = Sink::try_new(&handle).ok()?;
        let file = File::open(path).ok()?;
        let decoder = Decoder::new(BufReader::new(file)).ok()?;
        let duration = decoder
            .total_duration()
            .map(|d| d.as_secs_f64())
            .unwrap_or(0.0);
        sink.append(decoder);
        sink.set_speed(rate.clamp(0.75, 2.0));
        if position > 0.0 {
            let _ = sink.try_seek(Duration::from_secs_f64(position));
        }
        sink.pause();
        Some(Self {
            _stream: Some(stream),
            sink: Some(sink),
            rate: rate.clamp(0.75, 2.0),
            volume: 1.0,
            muted: false,
            position: position.max(0.0),
            duration,
            requested_play: false,
            emitted_end: false,
            error: Arc::new(Mutex::new(None)),
        })
    }

    pub fn play(&mut self) {
        self.requested_play = true;
        if let Some(sink) = &self.sink {
            sink.play();
        }
    }

    pub fn pause(&mut self) {
        self.requested_play = false;
        if let Some(sink) = &self.sink {
            sink.pause();
        }
    }

    pub fn wants_playback(&self) -> bool {
        self.requested_play
    }

    pub fn set_rate(&mut self, rate: f32) {
        self.rate = rate.clamp(0.75, 2.0);
        if let Some(sink) = &self.sink {
            sink.set_speed(self.rate);
        }
    }

    pub fn set_volume(&mut self, volume: f32) {
        self.volume = volume.clamp(0.0, 1.0);
        if let Some(sink) = &self.sink {
            sink.set_volume(if self.muted { 0.0 } else { self.volume });
        }
    }

    pub fn set_muted(&mut self, muted: bool) {
        self.muted = muted;
        if let Some(sink) = &self.sink {
            sink.set_volume(if self.muted { 0.0 } else { self.volume });
        }
    }

    pub fn seek(&mut self, position: f64) {
        self.position = position.max(0.0);
        if let Some(sink) = &self.sink {
            let _ = sink.try_seek(Duration::from_secs_f64(self.position));
        }
    }

    pub fn stop(&mut self) {
        self.requested_play = false;
        if let Some(sink) = &self.sink {
            sink.stop();
        }
    }

    pub fn latest_video_frame(&self) -> Option<VideoFrame> {
        None
    }

    pub fn poll(&mut self) -> Vec<PlaybackEvent> {
        let mut events = Vec::new();
        if let Ok(mut guard) = self.error.lock()
            && let Some(err) = guard.take()
        {
            self.requested_play = false;
            events.push(PlaybackEvent::Failed(PlaybackError::Backend(err)));
            return events;
        }
        if let Some(sink) = &self.sink {
            let pos = sink.get_pos().as_secs_f64();
            self.position = pos;
            let playing = self.requested_play && !sink.is_paused() && !sink.empty();
            events.push(PlaybackEvent::Progress(PlaybackSnapshot {
                is_playing: playing,
                is_buffering: false,
                is_connecting_slowly: false,
                position: self.position,
                duration: self.duration,
            }));
            if self.requested_play && sink.empty() && !self.emitted_end {
                self.emitted_end = true;
                self.requested_play = false;
                events.push(PlaybackEvent::Ended);
            }
        }
        events
    }
}
