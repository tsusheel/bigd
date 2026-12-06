use std::fs::OpenOptions;
use std::io;
use std::os::unix::io::AsRawFd;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use bigd_core::{PlaybackState, Result, Track};
use bigd_library::{read_full_metadata, scan_directories, write_metadata, ScanResult};
use bigd_player::{Player, PlayerEvent, RodioPlayer};
use bigd_storage::LibraryStore;
use bigd_tui::{render, Action, AppEffect, KeyMapper, TuiApp, ViewLayout};
use clap::Parser;
use crossterm::event::{self, Event, KeyEventKind};
use crossterm::execute;
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use ratatui::backend::CrosstermBackend;
use ratatui::Terminal;

#[derive(Debug, Parser)]
#[command(name = "bigd", about = "Before I Go Deaf — terminal music player")]
struct Cli {
    /// Music directories or files to scan and load.
    paths: Vec<PathBuf>,

    /// Path to the SQLite library database.
    #[arg(long)]
    db: Option<PathBuf>,
}

struct NoopPlayer;

impl Player for NoopPlayer {
    fn play_track(&self, _track: Track) -> Result<()> {
        Ok(())
    }
    fn play_track_at(&self, _track: Track, _position_secs: u64, _paused: bool) -> Result<()> {
        Ok(())
    }
    fn toggle_pause(&self) -> Result<()> {
        Ok(())
    }
    fn stop(&self) -> Result<()> {
        Ok(())
    }
    fn seek_relative(&self, _delta_secs: i64) -> Result<()> {
        Ok(())
    }
    fn set_volume(&self, _volume: f32) -> Result<()> {
        Ok(())
    }
    fn toggle_mute(&self) -> Result<()> {
        Ok(())
    }
    fn state(&self) -> PlaybackState {
        PlaybackState::default()
    }
    fn update_current_track(&self, _updated: &Track) {}
    fn try_recv_event(&self) -> Option<PlayerEvent> {
        None
    }
}

fn default_db_path() -> PathBuf {
    if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
        return PathBuf::from(xdg).join("bigd/library.db");
    }
    if let Ok(home) = std::env::var("HOME") {
        return PathBuf::from(home).join(".local/share/bigd/library.db");
    }
    PathBuf::from("bigd-library.db")
}

fn spawn_scan(roots: Vec<PathBuf>, tx: mpsc::Sender<ScanResult>) {
    thread::spawn(move || {
        let result = scan_directories(&roots);
        let _ = tx.send(result);
    });
}

/// Redirects `stderr` to a log file while the TUI is active so C libraries
/// like ALSA cannot corrupt the terminal screen.
struct StderrRedirect {
    saved_fd: i32,
}

impl StderrRedirect {
    fn to_log_near(db_path: &Path) -> Option<Self> {
        let log_path = db_path
            .parent()
            .map(|p| p.join("bigd.log"))
            .unwrap_or_else(|| PathBuf::from("bigd.log"));
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(log_path)
            .or_else(|_| OpenOptions::new().write(true).open("/dev/null"))
            .ok()?;

        unsafe {
            let saved_fd = libc::dup(libc::STDERR_FILENO);
            if saved_fd < 0 {
                return None;
            }
            if libc::dup2(file.as_raw_fd(), libc::STDERR_FILENO) < 0 {
                libc::close(saved_fd);
                return None;
            }
            Some(Self { saved_fd })
        }
    }
}

impl Drop for StderrRedirect {
    fn drop(&mut self) {
        unsafe {
            libc::dup2(self.saved_fd, libc::STDERR_FILENO);
            libc::close(self.saved_fd);
        }
    }
}

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let cli = Cli::parse();
    let db_path = cli.db.unwrap_or_else(default_db_path);
    let mut store = LibraryStore::open(&db_path)?;
    let _stderr_guard = StderrRedirect::to_log_near(&db_path);

    let mut roots = if !cli.paths.is_empty() {
        store.save_roots(&cli.paths)?;
        cli.paths
    } else {
        store.load_roots()?
    };

    let initial_tracks = store.load_tracks()?;
    let mut app = TuiApp::new(initial_tracks);

    let (player, audio_warning): (Box<dyn Player>, Option<String>) = match RodioPlayer::new() {
        Ok(p) => (Box::new(p), None),
        Err(err) => (Box::new(NoopPlayer), Some(format!("Audio disabled: {err}"))),
    };
    if let Some(warn) = audio_warning {
        app.status_message = Some(warn);
    }

    let (scan_tx, scan_rx) = mpsc::channel::<ScanResult>();
    if !roots.is_empty() && app.tracks.is_empty() {
        app.is_scanning = true;
        spawn_scan(roots.clone(), scan_tx.clone());
    }

    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let run_result = run_event_loop(
        &mut terminal,
        &mut app,
        &*player,
        &mut store,
        &mut roots,
        &scan_tx,
        &scan_rx,
    );

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;

    run_result?;
    Ok(())
}

fn run_event_loop(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    app: &mut TuiApp,
    player: &dyn Player,
    store: &mut LibraryStore,
    roots: &mut Vec<PathBuf>,
    scan_tx: &mpsc::Sender<ScanResult>,
    scan_rx: &mpsc::Receiver<ScanResult>,
) -> std::result::Result<(), Box<dyn std::error::Error>> {
    let mut keymap = KeyMapper::default();

    loop {
        if let Ok(scan) = scan_rx.try_recv() {
            app.is_scanning = false;
            let count = scan.tracks.len();
            if let Err(err) = store.replace_tracks(&scan.tracks) {
                app.status_message = Some(format!("Save error: {err}"));
            } else {
                app.set_tracks(scan.tracks);
                app.status_message = if scan.warnings.is_empty() {
                    Some(format!("Loaded {count} tracks"))
                } else {
                    Some(format!(
                        "Loaded {count} tracks ({} warnings)",
                        scan.warnings.len()
                    ))
                };
            }
        }

        while let Some(ev) = player.try_recv_event() {
            match ev {
                PlayerEvent::TrackFinished => {
                    if let Some(next) = app.next_track_for_playback() {
                        if let Err(err) = player.play_track(next) {
                            app.status_message = Some(err.to_string());
                        }
                    }
                }
                PlayerEvent::Error(msg) => {
                    app.status_message = Some(msg);
                }
            }
        }

        let playback = player.state();
        terminal.draw(|frame| render(frame, app, &playback))?;

        if event::poll(Duration::from_millis(100))? {
            if let Event::Key(key) = event::read()? {
                if key.kind != KeyEventKind::Press {
                    continue;
                }
                let action = keymap.map_key(app.key_context(), key);
                if action == Action::ToggleBlindMode && app.layout != ViewLayout::Blind {
                    app.capture_playback_for_blind(&playback);
                }
                match app.handle_action(action) {
                    AppEffect::None => {}
                    AppEffect::Quit => break,
                    AppEffect::PlayTrack(track) => {
                        app.status_message = None;
                        if let Err(err) = player.play_track(track) {
                            app.status_message = Some(err.to_string());
                        }
                    }
                    AppEffect::TogglePause => {
                        if player.state().current_track.is_none() {
                            if let Some(track) = app.play_selected_track() {
                                app.status_message = None;
                                if let Err(err) = player.play_track(track) {
                                    app.status_message = Some(err.to_string());
                                }
                            }
                        } else if let Err(err) = player.toggle_pause() {
                            app.status_message = Some(err.to_string());
                        }
                    }
                    AppEffect::Stop => {
                        let _ = player.stop();
                    }
                    AppEffect::SeekRelative(delta) => {
                        let _ = player.seek_relative(delta);
                    }
                    AppEffect::ChangeVolume(delta) => {
                        let next_vol = player.state().volume + delta;
                        let _ = player.set_volume(next_vol);
                    }
                    AppEffect::SetVolume(vol) => {
                        let _ = player.set_volume(vol);
                    }
                    AppEffect::ToggleMute => {
                        let _ = player.toggle_mute();
                    }
                    AppEffect::RestorePlayback {
                        track,
                        position_secs,
                        paused,
                    } => {
                        app.status_message = None;
                        match track {
                            Some(t) => {
                                if let Err(err) = player.play_track_at(t, position_secs, paused) {
                                    app.status_message = Some(err.to_string());
                                }
                            }
                            None => {
                                let _ = player.stop();
                            }
                        }
                    }
                    AppEffect::OpenMetadata(path) => match read_full_metadata(&path) {
                        Ok(meta) => app.open_metadata(meta),
                        Err(err) => app.status_message = Some(err.to_string()),
                    },
                    AppEffect::SaveMetadata(draft) => match write_metadata(&draft) {
                        Ok(updated_track) => {
                            if let Err(err) = store.update_track(&updated_track) {
                                app.status_message = Some(format!("Saved file, DB error: {err}"));
                            } else {
                                player.update_current_track(&updated_track);
                                match read_full_metadata(&updated_track.path) {
                                    Ok(updated_meta) => {
                                        app.apply_saved_track(updated_track, updated_meta);
                                    }
                                    Err(err) => app.status_message = Some(err.to_string()),
                                }
                            }
                        }
                        Err(err) => app.status_message = Some(err.to_string()),
                    },
                    AppEffect::Rescan => {
                        if roots.is_empty() {
                            *roots = store.load_roots()?;
                        }
                        if roots.is_empty() {
                            app.status_message =
                                Some("No music directories configured. Pass paths on CLI.".into());
                        } else {
                            app.is_scanning = true;
                            app.status_message = Some("Rescanning library...".into());
                            spawn_scan(roots.clone(), scan_tx.clone());
                        }
                    }
                }
            }
        }
    }

    Ok(())
}
