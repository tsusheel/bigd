use std::fs::File;
use std::io::BufReader;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use bigd_core::{AppError, PlaybackState, PlaybackStatus, Result, Track};
use rodio::{Decoder, OutputStream, Sink};

/// Events emitted by the audio backend.
#[derive(Debug, Clone)]
pub enum PlayerEvent {
    TrackFinished,
    Error(String),
}

/// Backend-agnostic audio player interface.
pub trait Player {
    fn play_track(&self, track: Track) -> Result<()>;
    fn play_track_at(&self, track: Track, position_secs: u64, paused: bool) -> Result<()>;
    fn toggle_pause(&self) -> Result<()>;
    fn stop(&self) -> Result<()>;
    fn seek_relative(&self, delta_secs: i64) -> Result<()>;
    fn set_volume(&self, volume: f32) -> Result<()>;
    fn toggle_mute(&self) -> Result<()>;
    fn state(&self) -> PlaybackState;
    fn update_current_track(&self, updated: &Track);
    fn try_recv_event(&self) -> Option<PlayerEvent>;
}

enum PlayerCommand {
    Play {
        track: Track,
        position_secs: u64,
        paused: bool,
    },
    TogglePause,
    Stop,
    SeekRelative(i64),
    SetVolume(f32),
    ToggleMute,
    Shutdown,
}

/// Fast pure-Rust audio player powered by `rodio` and `symphonia`.
pub struct RodioPlayer {
    cmd_tx: Sender<PlayerCommand>,
    event_rx: Mutex<Receiver<PlayerEvent>>,
    state: Arc<Mutex<PlaybackState>>,
}

impl RodioPlayer {
    pub fn new() -> Result<Self> {
        let (cmd_tx, cmd_rx) = mpsc::channel::<PlayerCommand>();
        let (event_tx, event_rx) = mpsc::channel::<PlayerEvent>();
        let (ready_tx, ready_rx) = mpsc::channel::<Result<()>>();
        let state = Arc::new(Mutex::new(PlaybackState::default()));
        let worker_state = Arc::clone(&state);

        thread::Builder::new()
            .name("bigd-audio".to_string())
            .spawn(move || run_audio_loop(cmd_rx, event_tx, ready_tx, worker_state))
            .map_err(|e| AppError::Playback(format!("Failed to start audio thread: {e}")))?;

        match ready_rx.recv() {
            Ok(Ok(())) => Ok(Self {
                cmd_tx,
                event_rx: Mutex::new(event_rx),
                state,
            }),
            Ok(Err(err)) => Err(err),
            Err(err) => Err(AppError::Playback(format!("Audio thread exited early: {err}"))),
        }
    }

    fn send(&self, cmd: PlayerCommand) -> Result<()> {
        self.cmd_tx
            .send(cmd)
            .map_err(|e| AppError::Playback(format!("Audio thread unavailable: {e}")))
    }
}

impl Drop for RodioPlayer {
    fn drop(&mut self) {
        let _ = self.cmd_tx.send(PlayerCommand::Shutdown);
    }
}

impl Player for RodioPlayer {
    fn play_track(&self, track: Track) -> Result<()> {
        self.send(PlayerCommand::Play {
            track,
            position_secs: 0,
            paused: false,
        })
    }

    fn play_track_at(&self, track: Track, position_secs: u64, paused: bool) -> Result<()> {
        self.send(PlayerCommand::Play {
            track,
            position_secs,
            paused,
        })
    }

    fn toggle_pause(&self) -> Result<()> {
        self.send(PlayerCommand::TogglePause)
    }

    fn stop(&self) -> Result<()> {
        self.send(PlayerCommand::Stop)
    }

    fn seek_relative(&self, delta_secs: i64) -> Result<()> {
        self.send(PlayerCommand::SeekRelative(delta_secs))
    }

    fn set_volume(&self, volume: f32) -> Result<()> {
        self.send(PlayerCommand::SetVolume(volume.clamp(0.0, 1.5)))
    }

    fn toggle_mute(&self) -> Result<()> {
        self.send(PlayerCommand::ToggleMute)
    }

    fn state(&self) -> PlaybackState {
        self.state.lock().map(|s| s.clone()).unwrap_or_default()
    }

    fn update_current_track(&self, updated: &Track) {
        if let Ok(mut s) = self.state.lock() {
            if let Some(ref mut cur) = s.current_track {
                if cur.path == updated.path {
                    let id = cur.id;
                    *cur = updated.clone();
                    cur.id = id;
                    s.duration_secs = updated.duration_secs;
                }
            }
        }
    }

    fn try_recv_event(&self) -> Option<PlayerEvent> {
        self.event_rx.lock().ok()?.try_recv().ok()
    }
}

fn run_audio_loop(
    cmd_rx: Receiver<PlayerCommand>,
    event_tx: Sender<PlayerEvent>,
    ready_tx: Sender<Result<()>>,
    state: Arc<Mutex<PlaybackState>>,
) {
    let (_stream, stream_handle) = match OutputStream::try_default() {
        Ok(pair) => {
            let _ = ready_tx.send(Ok(()));
            pair
        }
        Err(err) => {
            let _ = ready_tx.send(Err(AppError::Playback(format!(
                "No audio output device: {err}"
            ))));
            return;
        }
    };

    let mut sink: Option<Sink> = None;

    loop {
        match cmd_rx.recv_timeout(Duration::from_millis(100)) {
            Ok(PlayerCommand::Shutdown) => break,
            Ok(PlayerCommand::Play {
                track,
                position_secs,
                paused,
            }) => {
                if let Some(old) = sink.take() {
                    old.stop();
                }
                match open_and_play(&stream_handle, &track, position_secs, paused, &state) {
                    Ok(new_sink) => {
                        sink = Some(new_sink);
                    }
                    Err(msg) => {
                        if let Ok(mut s) = state.lock() {
                            s.status = PlaybackStatus::Stopped;
                            s.current_track = None;
                            s.position_secs = 0;
                            s.duration_secs = 0;
                        }
                        let _ = event_tx.send(PlayerEvent::Error(msg));
                    }
                }
            }
            Ok(PlayerCommand::TogglePause) => {
                if let Some(ref active) = sink {
                    if let Ok(mut s) = state.lock() {
                        if active.is_paused() {
                            active.play();
                            s.status = PlaybackStatus::Playing;
                        } else {
                            active.pause();
                            s.status = PlaybackStatus::Paused;
                        }
                    }
                }
            }
            Ok(PlayerCommand::Stop) => {
                if let Some(old) = sink.take() {
                    old.stop();
                }
                if let Ok(mut s) = state.lock() {
                    s.status = PlaybackStatus::Stopped;
                    s.current_track = None;
                    s.position_secs = 0;
                    s.duration_secs = 0;
                }
            }
            Ok(PlayerCommand::SeekRelative(delta_secs)) => {
                if let Some(ref active) = sink {
                    let cur = active.get_pos().as_secs() as i64;
                    let target = (cur + delta_secs).max(0) as u64;
                    if let Err(err) = active.try_seek(Duration::from_secs(target)) {
                        let _ = event_tx.send(PlayerEvent::Error(format!("Seek failed: {err}")));
                    } else if let Ok(mut s) = state.lock() {
                        s.position_secs = target;
                    }
                }
            }
            Ok(PlayerCommand::SetVolume(vol)) => {
                let clamped = vol.clamp(0.0, 1.5);
                if let Ok(mut s) = state.lock() {
                    s.volume = clamped;
                    if let Some(ref active) = sink {
                        active.set_volume(if s.muted { 0.0 } else { clamped });
                    }
                }
            }
            Ok(PlayerCommand::ToggleMute) => {
                if let Ok(mut s) = state.lock() {
                    s.muted = !s.muted;
                    if let Some(ref active) = sink {
                        active.set_volume(if s.muted { 0.0 } else { s.volume });
                    }
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }

        if let Some(ref active) = sink {
            let pos_secs = active.get_pos().as_secs();
            let finished = active.empty();
            if let Ok(mut s) = state.lock() {
                if s.status == PlaybackStatus::Playing {
                    s.position_secs = pos_secs;
                }
                if finished && s.status != PlaybackStatus::Stopped {
                    s.status = PlaybackStatus::Stopped;
                    s.position_secs = s.duration_secs;
                    let _ = event_tx.send(PlayerEvent::TrackFinished);
                }
            }
            if finished {
                sink = None;
            }
        }
    }
}

fn open_and_play(
    stream_handle: &rodio::OutputStreamHandle,
    track: &Track,
    position_secs: u64,
    paused: bool,
    state: &Arc<Mutex<PlaybackState>>,
) -> std::result::Result<Sink, String> {
    let file = File::open(&track.path)
        .map_err(|e| format!("Cannot open {}: {e}", track.path.display()))?;
    let source = Decoder::new(BufReader::new(file))
        .map_err(|e| format!("Cannot decode {}: {e}", track.path.display()))?;
    let sink = Sink::try_new(stream_handle)
        .map_err(|e| format!("Cannot create audio sink: {e}"))?;

    let (volume, muted) = state.lock().map(|s| (s.volume, s.muted)).unwrap_or((0.8, false));
    sink.set_volume(if muted { 0.0 } else { volume });
    sink.append(source);

    if position_secs > 0 {
        let _ = sink.try_seek(Duration::from_secs(position_secs));
    }
    if paused {
        sink.pause();
    }

    if let Ok(mut s) = state.lock() {
        s.status = if paused {
            PlaybackStatus::Paused
        } else {
            PlaybackStatus::Playing
        };
        s.duration_secs = track.duration_secs;
        s.position_secs = position_secs.min(track.duration_secs);
        s.current_track = Some(track.clone());
    }

    Ok(sink)
}
