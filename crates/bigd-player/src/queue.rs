use bigd_core::Track;

/// Ordered playback queue with an active cursor.
#[derive(Debug, Default, Clone)]
pub struct PlayQueue {
    items: Vec<Track>,
    current: Option<usize>,
}

impl PlayQueue {
    pub fn items(&self) -> &[Track] {
        &self.items
    }

    pub fn current_index(&self) -> Option<usize> {
        self.current
    }

    pub fn current(&self) -> Option<&Track> {
        self.current.and_then(|idx| self.items.get(idx))
    }

    /// Replaces the queue with `tracks` and selects `start_index`.
    pub fn set_queue(&mut self, tracks: Vec<Track>, start_index: usize) -> Option<&Track> {
        if tracks.is_empty() || start_index >= tracks.len() {
            self.items.clear();
            self.current = None;
            return None;
        }
        self.items = tracks;
        self.current = Some(start_index);
        self.current()
    }

    /// Replaces the queue with a shuffled copy of `tracks` and selects the first track.
    pub fn set_shuffled(&mut self, tracks: &[Track], mut seed: u64) -> Option<&Track> {
        if tracks.is_empty() {
            self.items.clear();
            self.current = None;
            return None;
        }
        let mut shuffled = tracks.to_vec();
        if seed == 0 {
            seed = 0x9E37_79B9_7F4A_7C15;
        }
        for i in (1..shuffled.len()).rev() {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            let j = (seed as usize) % (i + 1);
            shuffled.swap(i, j);
        }
        self.items = shuffled;
        self.current = Some(0);
        self.current()
    }

    /// Appends a single track to the end of the queue.
    pub fn push(&mut self, track: Track) {
        self.items.push(track);
    }

    /// Appends multiple tracks to the end of the queue.
    pub fn push_many(&mut self, tracks: Vec<Track>) {
        self.items.extend(tracks);
    }

    /// Advances to the next track in the queue.
    pub fn next_track(&mut self) -> Option<&Track> {
        let next_idx = match self.current {
            Some(idx) if idx + 1 < self.items.len() => idx + 1,
            None if !self.items.is_empty() => 0,
            _ => return None,
        };
        self.current = Some(next_idx);
        self.current()
    }

    /// Moves to the previous track in the queue.
    pub fn prev_track(&mut self) -> Option<&Track> {
        let prev_idx = match self.current {
            Some(idx) if idx > 0 => idx - 1,
            _ => return None,
        };
        self.current = Some(prev_idx);
        self.current()
    }

    /// Selects a specific index in the queue.
    pub fn select(&mut self, index: usize) -> Option<&Track> {
        if index < self.items.len() {
            self.current = Some(index);
            self.current()
        } else {
            None
        }
    }

    /// Removes the item at `index` and keeps `current` valid.
    pub fn remove(&mut self, index: usize) {
        if index >= self.items.len() {
            return;
        }
        self.items.remove(index);
        if self.items.is_empty() {
            self.current = None;
            return;
        }
        if let Some(cur) = self.current {
            if index < cur {
                self.current = Some(cur - 1);
            } else if index == cur && cur >= self.items.len() {
                self.current = Some(self.items.len() - 1);
            }
        }
    }

    /// Clears all items from the queue.
    pub fn clear(&mut self) {
        self.items.clear();
        self.current = None;
    }

    /// Updates any queued entries matching `updated.path` in place.
    pub fn update_track_by_path(&mut self, updated: &Track) {
        for item in &mut self.items {
            if item.path == updated.path {
                let id = item.id;
                *item = updated.clone();
                item.id = id;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    fn track(id: i64, title: &str) -> Track {
        Track {
            id,
            path: PathBuf::from(format!("/music/{title}.mp3")),
            title: title.to_string(),
            artist: "Artist".to_string(),
            album: "Album".to_string(),
            album_artist: None,
            track_number: Some(id as u32),
            disc_number: None,
            duration_secs: 180,
            codec: None,
            bitrate: None,
            file_size: 100,
            modified_unix: 0,
        }
    }

    #[test]
    fn navigates_queue_and_removes_items() {
        let mut q = PlayQueue::default();
        q.set_queue(vec![track(1, "A"), track(2, "B"), track(3, "C")], 0);
        assert_eq!(q.current().map(|t| t.title.as_str()), Some("A"));
        assert_eq!(q.next_track().map(|t| t.title.as_str()), Some("B"));
        assert_eq!(q.prev_track().map(|t| t.title.as_str()), Some("A"));

        q.remove(0);
        assert_eq!(q.items().len(), 2);
        assert_eq!(q.current().map(|t| t.title.as_str()), Some("B"));
    }
}
