use bigd_core::TrackMetadata;

/// Editable standard tag fields in the metadata view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetadataField {
    Title,
    Artist,
    Album,
    AlbumArtist,
    TrackNumber,
    DiscNumber,
    Year,
    Genre,
    Comment,
}

impl MetadataField {
    pub const ALL: [Self; 9] = [
        Self::Title,
        Self::Artist,
        Self::Album,
        Self::AlbumArtist,
        Self::TrackNumber,
        Self::DiscNumber,
        Self::Year,
        Self::Genre,
        Self::Comment,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Title => "Title",
            Self::Artist => "Artist",
            Self::Album => "Album",
            Self::AlbumArtist => "Album Artist",
            Self::TrackNumber => "Track #",
            Self::DiscNumber => "Disc #",
            Self::Year => "Year",
            Self::Genre => "Genre",
            Self::Comment => "Comment",
        }
    }
}

/// State for the full-area metadata viewer and editor.
#[derive(Debug, Clone)]
pub struct MetadataViewState {
    pub original: TrackMetadata,
    pub draft: TrackMetadata,
    pub edit_mode: bool,
    pub selected_field: usize,
    pub scroll: u16,
    pub editing_field: Option<MetadataField>,
    pub field_buffer: String,
    pub dirty: bool,
    pub confirm_discard: bool,
}

impl MetadataViewState {
    pub fn new(meta: TrackMetadata) -> Self {
        Self {
            original: meta.clone(),
            draft: meta,
            edit_mode: false,
            selected_field: 0,
            scroll: 0,
            editing_field: None,
            field_buffer: String::new(),
            dirty: false,
            confirm_discard: false,
        }
    }

    pub fn field_value(&self, field: MetadataField) -> String {
        match field {
            MetadataField::Title => self.draft.title.clone(),
            MetadataField::Artist => self.draft.artist.clone(),
            MetadataField::Album => self.draft.album.clone(),
            MetadataField::AlbumArtist => self.draft.album_artist.clone().unwrap_or_default(),
            MetadataField::TrackNumber => self
                .draft
                .track_number
                .map(|n| n.to_string())
                .unwrap_or_default(),
            MetadataField::DiscNumber => self
                .draft
                .disc_number
                .map(|n| n.to_string())
                .unwrap_or_default(),
            MetadataField::Year => self.draft.year.map(|y| y.to_string()).unwrap_or_default(),
            MetadataField::Genre => self.draft.genre.clone().unwrap_or_default(),
            MetadataField::Comment => self.draft.comment.clone().unwrap_or_default(),
        }
    }

    pub fn start_editing_selected(&mut self) {
        if let Some(&field) = MetadataField::ALL.get(self.selected_field) {
            self.field_buffer = self.field_value(field);
            self.editing_field = Some(field);
            self.confirm_discard = false;
        }
    }

    pub fn cancel_editing_field(&mut self) {
        self.editing_field = None;
        self.field_buffer.clear();
    }

    /// Commits `field_buffer` into `draft`, returning `Err` if a numeric field is invalid.
    pub fn commit_editing_field(&mut self) -> std::result::Result<(), String> {
        let Some(field) = self.editing_field else {
            return Ok(());
        };
        let trimmed = self.field_buffer.trim().to_string();
        let opt_text = if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.clone())
        };

        match field {
            MetadataField::Title => {
                if !trimmed.is_empty() {
                    self.draft.title = trimmed;
                }
            }
            MetadataField::Artist => {
                if !trimmed.is_empty() {
                    self.draft.artist = trimmed;
                }
            }
            MetadataField::Album => {
                if !trimmed.is_empty() {
                    self.draft.album = trimmed;
                }
            }
            MetadataField::AlbumArtist => self.draft.album_artist = opt_text,
            MetadataField::TrackNumber => {
                self.draft.track_number = parse_opt_u32(&trimmed, "Track #")?;
            }
            MetadataField::DiscNumber => {
                self.draft.disc_number = parse_opt_u32(&trimmed, "Disc #")?;
            }
            MetadataField::Year => {
                self.draft.year = parse_opt_u32(&trimmed, "Year")?;
            }
            MetadataField::Genre => self.draft.genre = opt_text,
            MetadataField::Comment => self.draft.comment = opt_text,
        }

        self.editing_field = None;
        self.field_buffer.clear();
        self.dirty = self.draft != self.original;
        Ok(())
    }

    pub fn mark_saved(&mut self, updated: TrackMetadata) {
        self.original = updated.clone();
        self.draft = updated;
        self.dirty = false;
        self.confirm_discard = false;
        self.editing_field = None;
        self.edit_mode = false;
    }
}

fn parse_opt_u32(val: &str, label: &str) -> std::result::Result<Option<u32>, String> {
    if val.is_empty() {
        return Ok(None);
    }
    val.parse::<u32>()
        .map(Some)
        .map_err(|_| format!("{label} must be a positive number"))
}
