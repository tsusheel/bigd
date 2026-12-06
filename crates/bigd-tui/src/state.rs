use std::path::PathBuf;

use bigd_core::{
    aggregate_albums, aggregate_artists, Album, Artist, PlaybackState, PlaybackStatus, Track,
    TrackMetadata,
};
use bigd_player::PlayQueue;
use bigd_search::{FuzzySearcher, LabelHit, SearchHit};

use crate::keymap::{Action, InputMode, KeyContext, Tab};
use crate::metadata_state::{MetadataField, MetadataViewState};

/// Top-level layout mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ViewLayout {
    #[default]
    Tabbed,
    MultiPane,
    Blind,
}

/// Focused pane when `ViewLayout::MultiPane` is active.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PaneFocus {
    #[default]
    Artists,
    Albums,
    Tracks,
    Queue,
}

impl PaneFocus {
    pub fn left(self) -> Self {
        match self {
            Self::Artists => Self::Artists,
            Self::Albums => Self::Artists,
            Self::Tracks => Self::Albums,
            Self::Queue => Self::Tracks,
        }
    }

    pub fn right(self, has_queue: bool) -> Self {
        match self {
            Self::Artists => Self::Albums,
            Self::Albums => Self::Tracks,
            Self::Tracks => {
                if has_queue {
                    Self::Queue
                } else {
                    Self::Tracks
                }
            }
            Self::Queue => Self::Queue,
        }
    }

    pub fn cycle(self, has_queue: bool) -> Self {
        match self {
            Self::Artists => Self::Albums,
            Self::Albums => Self::Tracks,
            Self::Tracks => {
                if has_queue {
                    Self::Queue
                } else {
                    Self::Artists
                }
            }
            Self::Queue => Self::Artists,
        }
    }
}

/// Drill-down location inside Artists or Albums views.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum DrillLevel {
    #[default]
    Root,
    ArtistAlbums(String),
    AlbumTracks {
        album: String,
        artist: String,
    },
}

/// Side-effect requested by the TUI state machine.
#[derive(Debug, Clone, PartialEq)]
pub enum AppEffect {
    None,
    PlayTrack(Track),
    TogglePause,
    Stop,
    SeekRelative(i64),
    ChangeVolume(f32),
    SetVolume(f32),
    ToggleMute,
    RestorePlayback {
        track: Option<Track>,
        position_secs: u64,
        paused: bool,
    },
    OpenMetadata(PathBuf),
    SaveMetadata(TrackMetadata),
    Rescan,
    Quit,
}

#[derive(Debug, Clone)]
struct BlindSnapshot {
    layout: ViewLayout,
    queue: PlayQueue,
    playback: Option<(Track, u64, bool)>,
}

/// Pure UI and library browsing state.
pub struct TuiApp {
    pub tracks: Vec<Track>,
    pub artists: Vec<Artist>,
    pub albums: Vec<Album>,
    pub queue: PlayQueue,

    pub layout: ViewLayout,
    pub prev_layout: ViewLayout,
    pub pane_focus: PaneFocus,
    pub pane_artist_idx: usize,
    pub pane_album_idx: usize,
    pub pane_track_idx: usize,
    pub pane_queue_idx: usize,

    pub tab: Tab,
    pub drill: DrillLevel,
    pub mode: InputMode,
    pub selected: usize,

    pub search_query: String,
    pub command_input: String,
    pub track_hits: Vec<SearchHit>,
    pub label_hits: Vec<LabelHit>,

    pub is_scanning: bool,
    pub show_help: bool,
    pub help_scroll: u16,
    pub metadata: Option<MetadataViewState>,
    pub status_message: Option<String>,

    blind_snapshot: Option<BlindSnapshot>,
    pending_playback_snapshot: Option<(Track, u64, bool)>,
    searcher: FuzzySearcher,
}

impl Default for TuiApp {
    fn default() -> Self {
        Self::new(Vec::new())
    }
}

impl TuiApp {
    pub fn new(tracks: Vec<Track>) -> Self {
        let mut app = Self {
            tracks: Vec::new(),
            artists: Vec::new(),
            albums: Vec::new(),
            queue: PlayQueue::default(),
            layout: ViewLayout::Tabbed,
            prev_layout: ViewLayout::Tabbed,
            pane_focus: PaneFocus::Artists,
            pane_artist_idx: 0,
            pane_album_idx: 0,
            pane_track_idx: 0,
            pane_queue_idx: 0,
            tab: Tab::Tracks,
            drill: DrillLevel::Root,
            mode: InputMode::Normal,
            selected: 0,
            search_query: String::new(),
            command_input: String::new(),
            track_hits: Vec::new(),
            label_hits: Vec::new(),
            is_scanning: false,
            show_help: false,
            help_scroll: 0,
            metadata: None,
            status_message: None,
            blind_snapshot: None,
            pending_playback_snapshot: None,
            searcher: FuzzySearcher::new(),
        };
        app.set_tracks(tracks);
        app
    }

    /// Replaces the track catalog and rebuilds artist/album summaries.
    pub fn set_tracks(&mut self, tracks: Vec<Track>) {
        self.artists = aggregate_artists(&tracks);
        self.albums = aggregate_albums(&tracks);
        self.tracks = tracks;
        self.refresh_filter();
        self.clamp_selection();
    }

    /// Returns the tracks visible in the current view (filtered by drill-down and search).
    pub fn visible_tracks(&self) -> Vec<&Track> {
        match (&self.tab, &self.drill) {
            (Tab::Tracks, _) => {
                if self.search_query.trim().is_empty() {
                    self.tracks.iter().collect()
                } else {
                    self.track_hits
                        .iter()
                        .filter_map(|h| self.tracks.get(h.index))
                        .collect()
                }
            }
            (Tab::Albums, DrillLevel::AlbumTracks { album, artist }) => {
                let scoped: Vec<&Track> = self
                    .tracks
                    .iter()
                    .filter(|t| &t.album == album && t.display_album_artist() == artist)
                    .collect();
                if self.search_query.trim().is_empty() {
                    scoped
                } else {
                    self.track_hits
                        .iter()
                        .filter_map(|h| scoped.get(h.index).copied())
                        .collect()
                }
            }
            _ => Vec::new(),
        }
    }

    /// Returns albums visible in the Artists -> ArtistAlbums or Albums Root view.
    pub fn visible_albums(&self) -> Vec<&Album> {
        let scoped: Vec<&Album> = match (&self.tab, &self.drill) {
            (Tab::Albums, DrillLevel::Root) => self.albums.iter().collect(),
            (Tab::Artists, DrillLevel::ArtistAlbums(artist)) => self
                .albums
                .iter()
                .filter(|a| &a.artist == artist)
                .collect(),
            _ => Vec::new(),
        };

        if self.search_query.trim().is_empty() {
            scoped
        } else {
            self.label_hits
                .iter()
                .filter_map(|h| scoped.get(h.index).copied())
                .collect()
        }
    }

    /// Returns artists visible in the Artists Root view.
    pub fn visible_artists(&self) -> Vec<&Artist> {
        if self.tab != Tab::Artists || self.drill != DrillLevel::Root {
            return Vec::new();
        }
        if self.search_query.trim().is_empty() {
            self.artists.iter().collect()
        } else {
            self.label_hits
                .iter()
                .filter_map(|h| self.artists.get(h.index))
                .collect()
        }
    }

    /// Artists shown in the left column of `ViewLayout::MultiPane`.
    pub fn pane_artists(&self) -> Vec<&Artist> {
        if self.layout == ViewLayout::MultiPane
            && self.pane_focus == PaneFocus::Artists
            && !self.search_query.trim().is_empty()
        {
            self.label_hits
                .iter()
                .filter_map(|h| self.artists.get(h.index))
                .collect()
        } else {
            self.artists.iter().collect()
        }
    }

    /// Albums shown in the middle column of `ViewLayout::MultiPane`.
    pub fn pane_albums(&self) -> Vec<&Album> {
        let artists = self.pane_artists();
        let Some(selected_artist) = artists.get(self.pane_artist_idx) else {
            return Vec::new();
        };
        let scoped: Vec<&Album> = self
            .albums
            .iter()
            .filter(|a| a.artist == selected_artist.name)
            .collect();

        if self.layout == ViewLayout::MultiPane
            && self.pane_focus == PaneFocus::Albums
            && !self.search_query.trim().is_empty()
        {
            self.label_hits
                .iter()
                .filter_map(|h| scoped.get(h.index).copied())
                .collect()
        } else {
            scoped
        }
    }

    /// Tracks shown in the right column of `ViewLayout::MultiPane`.
    pub fn pane_tracks(&self) -> Vec<&Track> {
        let albums = self.pane_albums();
        let Some(selected_album) = albums.get(self.pane_album_idx) else {
            return Vec::new();
        };
        let scoped: Vec<&Track> = self
            .tracks
            .iter()
            .filter(|t| {
                t.album == selected_album.name && t.display_album_artist() == selected_album.artist
            })
            .collect();

        if self.layout == ViewLayout::MultiPane
            && self.pane_focus == PaneFocus::Tracks
            && !self.search_query.trim().is_empty()
        {
            self.track_hits
                .iter()
                .filter_map(|h| scoped.get(h.index).copied())
                .collect()
        } else {
            scoped
        }
    }

    fn active_selection_mut(&mut self) -> &mut usize {
        if self.layout == ViewLayout::MultiPane {
            match self.pane_focus {
                PaneFocus::Artists => &mut self.pane_artist_idx,
                PaneFocus::Albums => &mut self.pane_album_idx,
                PaneFocus::Tracks => &mut self.pane_track_idx,
                PaneFocus::Queue => &mut self.pane_queue_idx,
            }
        } else {
            &mut self.selected
        }
    }

    pub fn current_len(&self) -> usize {
        if self.layout == ViewLayout::MultiPane {
            return match self.pane_focus {
                PaneFocus::Artists => self.pane_artists().len(),
                PaneFocus::Albums => self.pane_albums().len(),
                PaneFocus::Tracks => self.pane_tracks().len(),
                PaneFocus::Queue => self.queue.items().len(),
            };
        }
        match (&self.tab, &self.drill) {
            (Tab::Tracks, _) => self.visible_tracks().len(),
            (Tab::Artists, DrillLevel::Root) => self.visible_artists().len(),
            (Tab::Artists, DrillLevel::ArtistAlbums(_)) => self.visible_albums().len(),
            (Tab::Artists, DrillLevel::AlbumTracks { .. }) => {
                self.tracks_for_active_album().len()
            }
            (Tab::Albums, DrillLevel::Root) => self.visible_albums().len(),
            (Tab::Albums, DrillLevel::AlbumTracks { .. }) => self.visible_tracks().len(),
            (Tab::Queue, _) => self.queue.items().len(),
            _ => 0,
        }
    }

    pub fn tracks_for_active_album(&self) -> Vec<&Track> {
        if let DrillLevel::AlbumTracks { album, artist } = &self.drill {
            self.tracks
                .iter()
                .filter(|t| &t.album == album && t.display_album_artist() == artist)
                .collect()
        } else {
            Vec::new()
        }
    }

    /// Returns the active keybinding context for `KeyMapper`.
    pub fn key_context(&self) -> KeyContext {
        if self.show_help {
            return KeyContext::Help;
        }
        if self.layout == ViewLayout::Blind {
            return KeyContext::Blind;
        }
        if let Some(ref meta) = self.metadata {
            if meta.editing_field.is_some() {
                return KeyContext::MetadataFieldEdit;
            }
            if meta.edit_mode {
                return KeyContext::MetadataEdit;
            }
            return KeyContext::MetadataView;
        }
        match self.mode {
            InputMode::Normal => KeyContext::Normal,
            InputMode::Search => KeyContext::Search,
            InputMode::Command => KeyContext::Command,
        }
    }

    /// Returns the currently highlighted track, if any.
    pub fn selected_track(&self) -> Option<&Track> {
        if self.layout == ViewLayout::MultiPane {
            return match self.pane_focus {
                PaneFocus::Tracks => self.pane_tracks().get(self.pane_track_idx).copied(),
                PaneFocus::Queue => self.queue.items().get(self.pane_queue_idx),
                _ => None,
            };
        }
        match (&self.tab, &self.drill) {
            (Tab::Tracks, _) => self.visible_tracks().get(self.selected).copied(),
            (Tab::Artists, DrillLevel::AlbumTracks { .. }) => {
                self.tracks_for_active_album().get(self.selected).copied()
            }
            (Tab::Albums, DrillLevel::AlbumTracks { .. }) => {
                self.visible_tracks().get(self.selected).copied()
            }
            (Tab::Queue, _) => self.queue.items().get(self.selected),
            _ => None,
        }
    }

    /// Opens the full-area metadata view in read-only View Mode.
    pub fn open_metadata(&mut self, meta: TrackMetadata) {
        self.metadata = Some(MetadataViewState::new(meta));
        self.status_message = None;
    }

    /// Updates in-memory tracks, queue, artists, albums, and metadata view after saving.
    pub fn apply_saved_track(&mut self, updated_track: Track, updated_meta: TrackMetadata) {
        for t in &mut self.tracks {
            if t.path == updated_track.path {
                let id = t.id;
                *t = updated_track.clone();
                t.id = id;
            }
        }
        self.queue.update_track_by_path(&updated_track);
        self.artists = aggregate_artists(&self.tracks);
        self.albums = aggregate_albums(&self.tracks);
        self.refresh_filter();
        self.clamp_selection();
        if let Some(ref mut meta) = self.metadata {
            if meta.original.path == updated_meta.path {
                meta.mark_saved(updated_meta);
            }
        }
        self.status_message = Some("Saved metadata to file".to_string());
    }

    /// Processes a mapped user action and returns any side effect for the runtime.
    pub fn handle_action(&mut self, action: Action) -> AppEffect {
        if self.show_help {
            return self.handle_help_action(action);
        }
        if self.layout == ViewLayout::Blind {
            return self.handle_blind_action(action);
        }
        if self.metadata.is_some() {
            return self.handle_metadata_action(action);
        }
        match action {
            Action::None => AppEffect::None,
            Action::ToggleHelp => {
                self.show_help = true;
                self.help_scroll = 0;
                AppEffect::None
            }
            Action::Quit => AppEffect::Quit,
            Action::MoveDown => {
                let len = self.current_len();
                let sel = self.active_selection_mut();
                if len > 0 && *sel + 1 < len {
                    *sel += 1;
                    self.on_selection_moved();
                }
                AppEffect::None
            }
            Action::MoveUp => {
                let sel = self.active_selection_mut();
                let prev = *sel;
                *sel = sel.saturating_sub(1);
                if *sel != prev {
                    self.on_selection_moved();
                }
                AppEffect::None
            }
            Action::JumpTop => {
                *self.active_selection_mut() = 0;
                self.on_selection_moved();
                AppEffect::None
            }
            Action::JumpBottom => {
                let len = self.current_len();
                if len > 0 {
                    *self.active_selection_mut() = len - 1;
                    self.on_selection_moved();
                }
                AppEffect::None
            }
            Action::SwitchTab(tab) => {
                self.layout = ViewLayout::Tabbed;
                self.tab = tab;
                self.drill = DrillLevel::Root;
                self.selected = 0;
                self.refresh_filter();
                AppEffect::None
            }
            Action::ToggleViewLayout => {
                self.layout = match self.layout {
                    ViewLayout::Tabbed => ViewLayout::MultiPane,
                    ViewLayout::MultiPane => ViewLayout::Tabbed,
                    ViewLayout::Blind => ViewLayout::Blind,
                };
                self.search_query.clear();
                self.refresh_filter();
                self.clamp_selection();
                AppEffect::None
            }
            Action::ToggleBlindMode => self.enter_blind_mode(),
            Action::FocusNextPane => {
                if self.layout == ViewLayout::MultiPane {
                    let has_queue = !self.queue.items().is_empty();
                    self.pane_focus = self.pane_focus.cycle(has_queue);
                    self.search_query.clear();
                    self.refresh_filter();
                }
                AppEffect::None
            }
            Action::Back => self.go_back(),
            Action::Open => self.open_selected(),
            Action::StartSearch => {
                self.mode = InputMode::Search;
                AppEffect::None
            }
            Action::StartCommand => {
                self.mode = InputMode::Command;
                self.command_input.clear();
                AppEffect::None
            }
            Action::NextMatch => {
                let len = self.current_len();
                if len > 0 {
                    let sel = self.active_selection_mut();
                    *sel = (*sel + 1) % len;
                    self.on_selection_moved();
                }
                AppEffect::None
            }
            Action::PrevMatch => {
                let len = self.current_len();
                if len > 0 {
                    let sel = self.active_selection_mut();
                    *sel = if *sel == 0 { len - 1 } else { *sel - 1 };
                    self.on_selection_moved();
                }
                AppEffect::None
            }
            Action::AddToQueue => {
                self.add_selected_to_queue();
                AppEffect::None
            }
            Action::RemoveFromQueue => {
                if self.layout == ViewLayout::MultiPane && self.pane_focus == PaneFocus::Queue {
                    self.queue.remove(self.pane_queue_idx);
                    if self.queue.items().is_empty() {
                        self.pane_focus = PaneFocus::Tracks;
                    }
                    self.clamp_selection();
                } else if self.layout == ViewLayout::Tabbed && self.tab == Tab::Queue {
                    self.queue.remove(self.selected);
                    self.clamp_selection();
                }
                AppEffect::None
            }
            Action::TogglePause => AppEffect::TogglePause,
            Action::NextTrack => match self.queue.next_track().cloned() {
                Some(t) => AppEffect::PlayTrack(t),
                None => AppEffect::None,
            },
            Action::PrevTrack => match self.queue.prev_track().cloned() {
                Some(t) => AppEffect::PlayTrack(t),
                None => AppEffect::None,
            },
            Action::SeekForward => AppEffect::SeekRelative(5),
            Action::SeekBackward => AppEffect::SeekRelative(-5),
            Action::VolumeUp => AppEffect::ChangeVolume(0.05),
            Action::VolumeDown => AppEffect::ChangeVolume(-0.05),
            Action::ToggleMute => AppEffect::ToggleMute,
            Action::Escape => self.handle_escape(),
            Action::InputChar(c) => {
                match self.mode {
                    InputMode::Search => {
                        self.search_query.push(c);
                        *self.active_selection_mut() = 0;
                        self.on_selection_moved();
                        self.refresh_filter();
                    }
                    InputMode::Command => self.command_input.push(c),
                    InputMode::Normal => {}
                }
                AppEffect::None
            }
            Action::InputBackspace => {
                match self.mode {
                    InputMode::Search => {
                        self.search_query.pop();
                        *self.active_selection_mut() = 0;
                        self.on_selection_moved();
                        self.refresh_filter();
                    }
                    InputMode::Command => {
                        self.command_input.pop();
                    }
                    InputMode::Normal => {}
                }
                AppEffect::None
            }
            Action::InputSubmit => match self.mode {
                InputMode::Search => {
                    self.mode = InputMode::Normal;
                    AppEffect::None
                }
                InputMode::Command => self.execute_command(),
                InputMode::Normal => AppEffect::None,
            },
            Action::OpenMetadata => {
                if let Some(track) = self.selected_track() {
                    AppEffect::OpenMetadata(track.path.clone())
                } else {
                    self.status_message = Some("Select a track to view metadata".to_string());
                    AppEffect::None
                }
            }
            Action::EnterEditMode
            | Action::ExitEditMode
            | Action::EditField
            | Action::SaveMetadata
            | Action::CloseMetadata => AppEffect::None,
        }
    }

    /// Captures the live playback state right before entering Blind Mode.
    pub fn capture_playback_for_blind(&mut self, playback: &PlaybackState) {
        self.pending_playback_snapshot = match (&playback.current_track, playback.status) {
            (Some(track), PlaybackStatus::Playing) => {
                Some((track.clone(), playback.position_secs, false))
            }
            (Some(track), PlaybackStatus::Paused) => {
                Some((track.clone(), playback.position_secs, true))
            }
            _ => None,
        };
    }

    fn enter_blind_mode(&mut self) -> AppEffect {
        let prev_layout = match self.layout {
            ViewLayout::Blind => self.prev_layout,
            other => other,
        };
        self.prev_layout = prev_layout;
        self.blind_snapshot = Some(BlindSnapshot {
            layout: prev_layout,
            queue: self.queue.clone(),
            playback: self.pending_playback_snapshot.take(),
        });
        self.layout = ViewLayout::Blind;
        self.mode = InputMode::Normal;
        self.show_help = false;
        self.search_query.clear();
        self.status_message = None;

        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(1);
        match self.queue.set_shuffled(&self.tracks, seed).cloned() {
            Some(track) => AppEffect::PlayTrack(track),
            None => AppEffect::None,
        }
    }

    fn handle_metadata_action(&mut self, action: Action) -> AppEffect {
        let Some(ref mut meta) = self.metadata else {
            return AppEffect::None;
        };

        if meta.editing_field.is_some() {
            match action {
                Action::Escape => meta.cancel_editing_field(),
                Action::InputChar(c) => meta.field_buffer.push(c),
                Action::InputBackspace => {
                    meta.field_buffer.pop();
                }
                Action::InputSubmit => {
                    if let Err(err) = meta.commit_editing_field() {
                        self.status_message = Some(err);
                    } else {
                        self.status_message = None;
                    }
                }
                _ => {}
            }
            return AppEffect::None;
        }

        if meta.edit_mode {
            match action {
                Action::MoveDown => {
                    if meta.selected_field + 1 < MetadataField::ALL.len() {
                        meta.selected_field += 1;
                    }
                    meta.confirm_discard = false;
                }
                Action::MoveUp => {
                    meta.selected_field = meta.selected_field.saturating_sub(1);
                    meta.confirm_discard = false;
                }
                Action::JumpTop => {
                    meta.selected_field = 0;
                    meta.confirm_discard = false;
                }
                Action::JumpBottom => {
                    meta.selected_field = MetadataField::ALL.len().saturating_sub(1);
                    meta.confirm_discard = false;
                }
                Action::EditField => meta.start_editing_selected(),
                Action::SaveMetadata => {
                    let draft = meta.draft.clone();
                    return AppEffect::SaveMetadata(draft);
                }
                Action::ExitEditMode => {
                    if meta.dirty && !meta.confirm_discard {
                        meta.confirm_discard = true;
                        self.status_message =
                            Some("Unsaved edits. Press Esc again to discard, or s to save.".into());
                    } else {
                        meta.draft = meta.original.clone();
                        meta.dirty = false;
                        meta.confirm_discard = false;
                        meta.edit_mode = false;
                        self.status_message = None;
                    }
                }
                Action::ToggleHelp => {
                    self.show_help = true;
                    self.help_scroll = 0;
                }
                _ => {}
            }
            return AppEffect::None;
        }

        match action {
            Action::MoveDown => {
                meta.scroll = meta.scroll.saturating_add(1);
            }
            Action::MoveUp => {
                meta.scroll = meta.scroll.saturating_sub(1);
            }
            Action::JumpTop => {
                meta.scroll = 0;
            }
            Action::JumpBottom => {
                meta.scroll = u16::MAX;
            }
            Action::EnterEditMode => {
                meta.edit_mode = true;
                meta.selected_field = 0;
                meta.confirm_discard = false;
                self.status_message = None;
            }
            Action::CloseMetadata => {
                self.metadata = None;
                self.status_message = None;
            }
            Action::TogglePause => return AppEffect::TogglePause,
            Action::NextTrack => {
                if let Some(t) = self.queue.next_track().cloned() {
                    return AppEffect::PlayTrack(t);
                }
            }
            Action::PrevTrack => {
                if let Some(t) = self.queue.prev_track().cloned() {
                    return AppEffect::PlayTrack(t);
                }
            }
            Action::SeekForward => return AppEffect::SeekRelative(5),
            Action::SeekBackward => return AppEffect::SeekRelative(-5),
            Action::VolumeUp => return AppEffect::ChangeVolume(0.05),
            Action::VolumeDown => return AppEffect::ChangeVolume(-0.05),
            Action::ToggleMute => return AppEffect::ToggleMute,
            Action::ToggleHelp => {
                self.show_help = true;
                self.help_scroll = 0;
            }
            _ => {}
        }
        AppEffect::None
    }

    fn handle_help_action(&mut self, action: Action) -> AppEffect {
        match action {
            Action::ToggleHelp | Action::Escape | Action::Quit => {
                self.show_help = false;
                self.help_scroll = 0;
            }
            Action::MoveDown => {
                self.help_scroll = self.help_scroll.saturating_add(1);
            }
            Action::MoveUp => {
                self.help_scroll = self.help_scroll.saturating_sub(1);
            }
            Action::JumpTop => {
                self.help_scroll = 0;
            }
            Action::JumpBottom => {
                self.help_scroll = u16::MAX;
            }
            _ => {}
        }
        AppEffect::None
    }

    fn handle_blind_action(&mut self, action: Action) -> AppEffect {
        match action {
            Action::ToggleBlindMode => {
                self.show_help = false;
                if let Some(snap) = self.blind_snapshot.take() {
                    self.layout = snap.layout;
                    self.queue = snap.queue;
                    match snap.playback {
                        Some((track, position_secs, paused)) => AppEffect::RestorePlayback {
                            track: Some(track),
                            position_secs,
                            paused,
                        },
                        None => AppEffect::RestorePlayback {
                            track: None,
                            position_secs: 0,
                            paused: false,
                        },
                    }
                } else {
                    self.layout = self.prev_layout;
                    AppEffect::RestorePlayback {
                        track: None,
                        position_secs: 0,
                        paused: false,
                    }
                }
            }
            Action::ToggleHelp => {
                self.show_help = !self.show_help;
                AppEffect::None
            }
            Action::Escape => {
                self.show_help = false;
                AppEffect::None
            }
            Action::Quit => {
                if self.show_help {
                    self.show_help = false;
                    AppEffect::None
                } else {
                    AppEffect::Quit
                }
            }
            Action::TogglePause => AppEffect::TogglePause,
            Action::NextTrack => match self.next_track_for_playback() {
                Some(t) => AppEffect::PlayTrack(t),
                None => AppEffect::None,
            },
            Action::VolumeUp => AppEffect::ChangeVolume(0.05),
            Action::VolumeDown => AppEffect::ChangeVolume(-0.05),
            Action::ToggleMute => AppEffect::ToggleMute,
            _ => AppEffect::None,
        }
    }

    /// Advances the queue, reshuffling automatically when in Blind Mode.
    pub fn next_track_for_playback(&mut self) -> Option<Track> {
        if let Some(track) = self.queue.next_track().cloned() {
            return Some(track);
        }
        if self.layout == ViewLayout::Blind && !self.tracks.is_empty() {
            let seed = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos() as u64)
                .unwrap_or(1);
            return self.queue.set_shuffled(&self.tracks, seed).cloned();
        }
        None
    }

    fn handle_escape(&mut self) -> AppEffect {
        match self.mode {
            InputMode::Search => {
                self.mode = InputMode::Normal;
                if !self.search_query.is_empty() {
                    self.search_query.clear();
                    self.refresh_filter();
                }
                AppEffect::None
            }
            InputMode::Command => {
                self.mode = InputMode::Normal;
                self.command_input.clear();
                AppEffect::None
            }
            InputMode::Normal => {
                if self.show_help {
                    self.show_help = false;
                    AppEffect::None
                } else if !self.search_query.is_empty() {
                    self.search_query.clear();
                    self.refresh_filter();
                    self.selected = 0;
                    AppEffect::None
                } else {
                    self.go_back()
                }
            }
        }
    }

    fn on_selection_moved(&mut self) {
        if self.layout != ViewLayout::MultiPane {
            return;
        }
        match self.pane_focus {
            PaneFocus::Artists => {
                self.pane_album_idx = 0;
                self.pane_track_idx = 0;
            }
            PaneFocus::Albums => {
                self.pane_track_idx = 0;
            }
            PaneFocus::Tracks | PaneFocus::Queue => {}
        }
    }

    fn go_back(&mut self) -> AppEffect {
        if self.layout == ViewLayout::MultiPane {
            self.pane_focus = self.pane_focus.left();
            self.search_query.clear();
            self.refresh_filter();
            return AppEffect::None;
        }
        match (&self.tab, &self.drill) {
            (Tab::Artists, DrillLevel::AlbumTracks { artist, .. }) => {
                self.drill = DrillLevel::ArtistAlbums(artist.clone());
                self.selected = 0;
                self.refresh_filter();
            }
            (Tab::Artists, DrillLevel::ArtistAlbums(_))
            | (Tab::Albums, DrillLevel::AlbumTracks { .. }) => {
                self.drill = DrillLevel::Root;
                self.selected = 0;
                self.refresh_filter();
            }
            _ => {}
        }
        AppEffect::None
    }

    /// Starts playing the currently selected track (if a track-level view is active).
    pub fn play_selected_track(&mut self) -> Option<Track> {
        if self.layout == ViewLayout::MultiPane {
            if self.pane_focus == PaneFocus::Queue {
                return self.queue.select(self.pane_queue_idx).cloned();
            }
            let tracks: Vec<Track> = self.pane_tracks().into_iter().cloned().collect();
            let idx = if self.pane_focus == PaneFocus::Tracks {
                self.pane_track_idx
            } else {
                0
            };
            return self.queue.set_queue(tracks, idx).cloned();
        }
        match (&self.tab, &self.drill) {
            (Tab::Tracks, _) => {
                let tracks: Vec<Track> = self.visible_tracks().into_iter().cloned().collect();
                self.queue.set_queue(tracks, self.selected).cloned()
            }
            (Tab::Artists, DrillLevel::AlbumTracks { .. })
            | (Tab::Albums, DrillLevel::AlbumTracks { .. }) => {
                let tracks: Vec<Track> =
                    self.tracks_for_active_album().into_iter().cloned().collect();
                self.queue.set_queue(tracks, self.selected).cloned()
            }
            (Tab::Queue, _) => self.queue.select(self.selected).cloned(),
            _ => None,
        }
    }

    fn open_selected(&mut self) -> AppEffect {
        if self.layout == ViewLayout::MultiPane {
            match self.pane_focus {
                PaneFocus::Artists | PaneFocus::Albums => {
                    let has_queue = !self.queue.items().is_empty();
                    self.pane_focus = self.pane_focus.right(has_queue);
                    self.search_query.clear();
                    self.refresh_filter();
                    return AppEffect::None;
                }
                PaneFocus::Tracks | PaneFocus::Queue => {
                    if let Some(track) = self.play_selected_track() {
                        return AppEffect::PlayTrack(track);
                    }
                    return AppEffect::None;
                }
            }
        }
        if let Some(track) = self.play_selected_track() {
            return AppEffect::PlayTrack(track);
        }
        match (&self.tab, &self.drill) {
            (Tab::Artists, DrillLevel::Root) => {
                if let Some(artist) = self.visible_artists().get(self.selected) {
                    self.drill = DrillLevel::ArtistAlbums(artist.name.clone());
                    self.selected = 0;
                    self.search_query.clear();
                    self.refresh_filter();
                }
            }
            (Tab::Artists, DrillLevel::ArtistAlbums(_)) | (Tab::Albums, DrillLevel::Root) => {
                if let Some(album) = self.visible_albums().get(self.selected) {
                    self.drill = DrillLevel::AlbumTracks {
                        album: album.name.clone(),
                        artist: album.artist.clone(),
                    };
                    self.selected = 0;
                    self.search_query.clear();
                    self.refresh_filter();
                }
            }
            _ => {}
        }
        AppEffect::None
    }

    fn add_selected_to_queue(&mut self) {
        if self.layout == ViewLayout::MultiPane {
            match self.pane_focus {
                PaneFocus::Artists => {
                    if let Some(artist) = self.pane_artists().get(self.pane_artist_idx) {
                        let name = artist.name.clone();
                        let tracks: Vec<Track> = self
                            .tracks
                            .iter()
                            .filter(|t| t.display_album_artist() == name)
                            .cloned()
                            .collect();
                        let count = tracks.len();
                        self.queue.push_many(tracks);
                        self.status_message = Some(format!("Queued {count} tracks by {name}"));
                    }
                }
                PaneFocus::Albums => {
                    let tracks: Vec<Track> = self.pane_tracks().into_iter().cloned().collect();
                    let count = tracks.len();
                    if let Some(album) = self.pane_albums().get(self.pane_album_idx) {
                        self.status_message =
                            Some(format!("Queued {count} tracks from {}", album.name));
                    }
                    self.queue.push_many(tracks);
                }
                PaneFocus::Tracks => {
                    if let Some(track) = self.pane_tracks().get(self.pane_track_idx).copied().cloned() {
                        self.status_message = Some(format!("Queued: {}", track.title));
                        self.queue.push(track);
                    }
                }
                PaneFocus::Queue => {}
            }
            return;
        }
        match (&self.tab, &self.drill) {
            (Tab::Tracks, _) => {
                if let Some(track) = self.visible_tracks().get(self.selected).copied().cloned() {
                    self.status_message = Some(format!("Queued: {}", track.title));
                    self.queue.push(track);
                }
            }
            (Tab::Artists, DrillLevel::AlbumTracks { .. })
            | (Tab::Albums, DrillLevel::AlbumTracks { .. }) => {
                if let Some(track) = self.tracks_for_active_album().get(self.selected).copied().cloned() {
                    self.status_message = Some(format!("Queued: {}", track.title));
                    self.queue.push(track);
                }
            }
            (Tab::Artists, DrillLevel::ArtistAlbums(_)) | (Tab::Albums, DrillLevel::Root) => {
                if let Some(album) = self.visible_albums().get(self.selected) {
                    let album_name = album.name.clone();
                    let artist_name = album.artist.clone();
                    let tracks: Vec<Track> = self
                        .tracks
                        .iter()
                        .filter(|t| {
                            t.album == album_name && t.display_album_artist() == artist_name
                        })
                        .cloned()
                        .collect();
                    let count = tracks.len();
                    self.queue.push_many(tracks);
                    self.status_message = Some(format!("Queued {count} tracks from {album_name}"));
                }
            }
            _ => {}
        }
    }

    fn execute_command(&mut self) -> AppEffect {
        let cmd = self.command_input.trim().to_string();
        self.command_input.clear();
        self.mode = InputMode::Normal;

        if cmd == "q" || cmd == "quit" {
            return AppEffect::Quit;
        }
        if cmd == "rescan" {
            return AppEffect::Rescan;
        }
        if cmd == "clear" {
            self.queue.clear();
            if self.pane_focus == PaneFocus::Queue {
                self.pane_focus = PaneFocus::Tracks;
            }
            self.status_message = Some("Queue cleared".to_string());
            return AppEffect::Stop;
        }
        if let Some(rest) = cmd.strip_prefix("vol ") {
            if let Ok(pct) = rest.trim().parse::<u8>() {
                return AppEffect::SetVolume((pct as f32 / 100.0).clamp(0.0, 1.5));
            }
        }
        self.status_message = Some(format!("Unknown command: {cmd}"));
        AppEffect::None
    }

    pub fn refresh_filter(&mut self) {
        self.track_hits.clear();
        self.label_hits.clear();

        if self.search_query.trim().is_empty() {
            return;
        }

        if self.layout == ViewLayout::MultiPane {
            match self.pane_focus {
                PaneFocus::Artists => {
                    let labels: Vec<&str> = self.artists.iter().map(|a| a.name.as_str()).collect();
                    self.label_hits = self.searcher.search_labels(&self.search_query, &labels);
                }
                PaneFocus::Albums => {
                    if let Some(artist) = self.pane_artists().get(self.pane_artist_idx) {
                        let artist_name = artist.name.clone();
                        let labels: Vec<&str> = self
                            .albums
                            .iter()
                            .filter(|a| a.artist == artist_name)
                            .map(|a| a.name.as_str())
                            .collect();
                        self.label_hits = self.searcher.search_labels(&self.search_query, &labels);
                    }
                }
                PaneFocus::Tracks => {
                    if let Some(album) = self.pane_albums().get(self.pane_album_idx) {
                        let album_name = album.name.clone();
                        let artist_name = album.artist.clone();
                        let scoped: Vec<Track> = self
                            .tracks
                            .iter()
                            .filter(|t| {
                                t.album == album_name && t.display_album_artist() == artist_name
                            })
                            .cloned()
                            .collect();
                        self.track_hits = self.searcher.search_tracks(&self.search_query, &scoped);
                    }
                }
                PaneFocus::Queue => {}
            }
            self.clamp_selection();
            return;
        }

        match (&self.tab, &self.drill) {
            (Tab::Tracks, _) => {
                self.track_hits = self.searcher.search_tracks(&self.search_query, &self.tracks);
            }
            (Tab::Artists, DrillLevel::Root) => {
                let labels: Vec<&str> = self.artists.iter().map(|a| a.name.as_str()).collect();
                self.label_hits = self.searcher.search_labels(&self.search_query, &labels);
            }
            (Tab::Artists, DrillLevel::ArtistAlbums(artist)) => {
                let labels: Vec<&str> = self
                    .albums
                    .iter()
                    .filter(|a| &a.artist == artist)
                    .map(|a| a.name.as_str())
                    .collect();
                self.label_hits = self.searcher.search_labels(&self.search_query, &labels);
            }
            (Tab::Albums, DrillLevel::Root) => {
                let labels: Vec<&str> = self.albums.iter().map(|a| a.name.as_str()).collect();
                self.label_hits = self.searcher.search_labels(&self.search_query, &labels);
            }
            (Tab::Albums, DrillLevel::AlbumTracks { album, artist }) => {
                let scoped: Vec<Track> = self
                    .tracks
                    .iter()
                    .filter(|t| &t.album == album && t.display_album_artist() == artist)
                    .cloned()
                    .collect();
                self.track_hits = self.searcher.search_tracks(&self.search_query, &scoped);
            }
            _ => {}
        }
        self.clamp_selection();
    }

    fn clamp_selection(&mut self) {
        let len = self.current_len();
        let sel = self.active_selection_mut();
        if len == 0 {
            *sel = 0;
        } else if *sel >= len {
            *sel = len - 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    fn track(id: i64, title: &str, artist: &str, album: &str) -> Track {
        Track {
            id,
            path: PathBuf::from(format!("/music/{title}.flac")),
            title: title.to_string(),
            artist: artist.to_string(),
            album: album.to_string(),
            album_artist: None,
            track_number: Some(id as u32),
            disc_number: Some(1),
            duration_secs: 200,
            codec: None,
            bitrate: None,
            file_size: 1000,
            modified_unix: 0,
        }
    }

    #[test]
    fn drills_from_artist_to_album_to_tracks() {
        let mut app = TuiApp::new(vec![
            track(1, "Yellow", "Coldplay", "Parachutes"),
            track(2, "Time", "Pink Floyd", "Dark Side"),
        ]);

        app.handle_action(Action::SwitchTab(Tab::Artists));
        assert_eq!(app.visible_artists().len(), 2);

        app.handle_action(Action::Open);
        assert_eq!(app.drill, DrillLevel::ArtistAlbums("Coldplay".to_string()));
        assert_eq!(app.visible_albums().len(), 1);

        app.handle_action(Action::Open);
        assert_eq!(
            app.drill,
            DrillLevel::AlbumTracks {
                album: "Parachutes".to_string(),
                artist: "Coldplay".to_string()
            }
        );

        let eff = app.handle_action(Action::Open);
        assert!(matches!(eff, AppEffect::PlayTrack(ref t) if t.title == "Yellow"));
    }

    #[test]
    fn multi_pane_cascades_and_plays() {
        let mut app = TuiApp::new(vec![
            track(1, "Yellow", "Coldplay", "Parachutes"),
            track(2, "Time", "Pink Floyd", "Dark Side"),
        ]);

        app.handle_action(Action::ToggleViewLayout);
        assert_eq!(app.layout, ViewLayout::MultiPane);
        assert_eq!(app.pane_artists().len(), 2);

        app.handle_action(Action::MoveDown);
        assert_eq!(app.pane_albums().len(), 1);
        assert_eq!(app.pane_albums()[0].name, "Dark Side");

        app.handle_action(Action::Open);
        assert_eq!(app.pane_focus, PaneFocus::Albums);
        app.handle_action(Action::Open);
        assert_eq!(app.pane_focus, PaneFocus::Tracks);

        let eff = app.handle_action(Action::Open);
        assert!(matches!(eff, AppEffect::PlayTrack(ref t) if t.title == "Time"));
    }

    #[test]
    fn blind_mode_shuffles_and_restricts_actions() {
        let mut app = TuiApp::new(vec![
            track(1, "Yellow", "Coldplay", "Parachutes"),
            track(2, "Time", "Pink Floyd", "Dark Side"),
        ]);

        let eff = app.handle_action(Action::ToggleBlindMode);
        assert_eq!(app.layout, ViewLayout::Blind);
        assert!(matches!(eff, AppEffect::PlayTrack(_)));

        // Other navigation/search actions are ignored in Blind Mode
        assert_eq!(app.handle_action(Action::StartSearch), AppEffect::None);
        assert_eq!(app.mode, InputMode::Normal);
        assert_eq!(app.handle_action(Action::SwitchTab(Tab::Albums)), AppEffect::None);
        assert_eq!(app.layout, ViewLayout::Blind);

        // Next track works and cycles
        assert!(matches!(app.handle_action(Action::NextTrack), AppEffect::PlayTrack(_)));

        // Exiting blind mode restores previous layout and previous playback state
        let exit_eff = app.handle_action(Action::ToggleBlindMode);
        assert_eq!(app.layout, ViewLayout::Tabbed);
        assert!(matches!(
            exit_eff,
            AppEffect::RestorePlayback {
                track: None,
                position_secs: 0,
                paused: false
            }
        ));
    }

    #[test]
    fn blind_mode_restores_previous_track_and_timestamp() {
        let t1 = track(1, "Yellow", "Coldplay", "Parachutes");
        let t2 = track(2, "Time", "Pink Floyd", "Dark Side");
        let mut app = TuiApp::new(vec![t1.clone(), t2]);
        app.queue.set_queue(vec![t1.clone()], 0);

        let playback = PlaybackState {
            status: PlaybackStatus::Paused,
            current_track: Some(t1.clone()),
            position_secs: 92,
            duration_secs: 200,
            volume: 0.8,
            muted: false,
        };
        app.capture_playback_for_blind(&playback);
        app.handle_action(Action::ToggleBlindMode);
        assert_eq!(app.layout, ViewLayout::Blind);

        let exit_eff = app.handle_action(Action::ToggleBlindMode);
        assert_eq!(app.queue.items().len(), 1);
        assert_eq!(app.queue.current().map(|t| t.title.as_str()), Some("Yellow"));
        assert!(matches!(
            exit_eff,
            AppEffect::RestorePlayback {
                track: Some(ref t),
                position_secs: 92,
                paused: true
            } if t.title == "Yellow"
        ));
    }
}
