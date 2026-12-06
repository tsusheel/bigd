use std::path::Path;

use bigd_core::{AppError, Result, Track, TrackMetadata};
use lofty::config::{ParseOptions, WriteOptions};
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::probe::Probe;
use lofty::tag::{Accessor, ItemKey, ItemValue, Tag, TagExt};

use crate::scanner::read_track_metadata;

/// Reads all editable tags, raw tag items, and audio properties for a single file.
pub fn read_full_metadata(path: &Path) -> Result<TrackMetadata> {
    let file_size = std::fs::metadata(path)?.len();
    let fallback_title = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Unknown Track")
        .to_string();

    let tagged_file = Probe::open(path)
        .map_err(|e| AppError::Metadata {
            path: path.display().to_string(),
            message: e.to_string(),
        })?
        .options(ParseOptions::new().read_cover_art(false))
        .read()
        .map_err(|e| AppError::Metadata {
            path: path.display().to_string(),
            message: e.to_string(),
        })?;

    let props = tagged_file.properties();
    let tag = tagged_file
        .primary_tag()
        .or_else(|| tagged_file.first_tag());

    let title = tag
        .and_then(|t| t.title())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or(fallback_title);
    let artist = tag
        .and_then(|t| t.artist())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Unknown Artist".to_string());
    let album = tag
        .and_then(|t| t.album())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Unknown Album".to_string());
    let album_artist = tag
        .and_then(|t| t.get_string(&ItemKey::AlbumArtist))
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let track_number = tag.and_then(|t| t.track());
    let disc_number = tag.and_then(|t| t.disk());
    let year = tag.and_then(|t| t.year());
    let genre = tag
        .and_then(|t| t.genre())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let comment = tag
        .and_then(|t| t.comment())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let mut raw_tags = Vec::new();
    if let Some(t) = tag {
        for item in t.items() {
            let key = format!("{:?}", item.key());
            let val = match item.value() {
                ItemValue::Text(s) | ItemValue::Locator(s) => s.clone(),
                ItemValue::Binary(b) => format!("<binary {} bytes>", b.len()),
            };
            raw_tags.push((key, val));
        }
    }

    Ok(TrackMetadata {
        path: path.to_path_buf(),
        title,
        artist,
        album,
        album_artist,
        track_number,
        disc_number,
        year,
        genre,
        comment,
        duration_secs: props.duration().as_secs(),
        codec: Some(format!("{:?}", tagged_file.file_type())),
        bitrate: props.audio_bitrate(),
        sample_rate: props.sample_rate(),
        channels: props.channels(),
        file_size,
        raw_tags,
    })
}

/// Writes edited metadata back to the audio file on disk and returns the refreshed `Track`.
pub fn write_metadata(meta: &TrackMetadata) -> Result<Track> {
    let path = &meta.path;
    let mut tagged_file = Probe::open(path)
        .map_err(|e| AppError::Metadata {
            path: path.display().to_string(),
            message: e.to_string(),
        })?
        .options(ParseOptions::new().read_cover_art(true))
        .read()
        .map_err(|e| AppError::Metadata {
            path: path.display().to_string(),
            message: e.to_string(),
        })?;

    if tagged_file.primary_tag().is_none() {
        let tag_type = tagged_file.file_type().primary_tag_type();
        tagged_file.insert_tag(Tag::new(tag_type));
    }

    let tag = tagged_file
        .primary_tag_mut()
        .ok_or_else(|| AppError::Metadata {
            path: path.display().to_string(),
            message: "File format does not support a primary tag".to_string(),
        })?;

    set_or_remove_key(tag, ItemKey::TrackTitle, &meta.title);
    set_or_remove_key(tag, ItemKey::TrackArtist, &meta.artist);
    set_or_remove_key(tag, ItemKey::AlbumTitle, &meta.album);
    set_or_remove_key(
        tag,
        ItemKey::AlbumArtist,
        meta.album_artist.as_deref().unwrap_or(""),
    );

    match meta.track_number {
        Some(n) => tag.set_track(n),
        None => tag.remove_track(),
    }
    match meta.disc_number {
        Some(n) => tag.set_disk(n),
        None => tag.remove_disk(),
    }
    match meta.year {
        Some(y) => tag.set_year(y),
        None => tag.remove_year(),
    }

    set_or_remove_key(tag, ItemKey::Genre, meta.genre.as_deref().unwrap_or(""));
    set_or_remove_key(tag, ItemKey::Comment, meta.comment.as_deref().unwrap_or(""));

    tag.save_to_path(path, WriteOptions::default())
        .map_err(|e| AppError::Metadata {
            path: path.display().to_string(),
            message: format!("Failed to save tags: {e}"),
        })?;

    read_track_metadata(path).map_err(|message| AppError::Metadata {
        path: path.display().to_string(),
        message,
    })
}

fn set_or_remove_key(tag: &mut Tag, key: ItemKey, val: &str) {
    let trimmed = val.trim();
    if trimmed.is_empty() {
        tag.remove_key(&key);
    } else {
        tag.insert_text(key, trimmed.to_string());
    }
}
