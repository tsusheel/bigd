use bigd_core::Track;
use nucleo_matcher::pattern::{Atom, AtomKind, CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Config, Matcher, Utf32Str};

/// A ranked fuzzy search match for a track.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchHit {
    pub index: usize,
    pub score: u32,
    pub title_indices: Vec<u32>,
    pub artist_indices: Vec<u32>,
    pub album_indices: Vec<u32>,
}

/// A ranked fuzzy search match for a plain label (artist or album).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LabelHit {
    pub index: usize,
    pub score: u32,
    pub indices: Vec<u32>,
}

/// Reusable fuzzy searcher backed by `nucleo-matcher`.
pub struct FuzzySearcher {
    matcher: Matcher,
    buf: Vec<char>,
}

impl Default for FuzzySearcher {
    fn default() -> Self {
        Self::new()
    }
}

impl FuzzySearcher {
    pub fn new() -> Self {
        Self {
            matcher: Matcher::new(Config::DEFAULT),
            buf: Vec::new(),
        }
    }

    /// Searches tracks across title, artist, album, album_artist, and file name.
    pub fn search_tracks(&mut self, query: &str, tracks: &[Track]) -> Vec<SearchHit> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return tracks
                .iter()
                .enumerate()
                .map(|(index, _)| SearchHit {
                    index,
                    score: 0,
                    title_indices: Vec::new(),
                    artist_indices: Vec::new(),
                    album_indices: Vec::new(),
                })
                .collect();
        }

        let pattern = Pattern::parse(trimmed, CaseMatching::Ignore, Normalization::Smart);
        let tokens: Vec<Atom> = trimmed
            .split_whitespace()
            .map(|t| Atom::new(t, CaseMatching::Ignore, Normalization::Smart, AtomKind::Fuzzy, false))
            .collect();

        let mut hits = Vec::new();
        for (index, track) in tracks.iter().enumerate() {
            let combined = format!(
                "{} {} {} {} {}",
                track.title,
                track.artist,
                track.album,
                track.album_artist.as_deref().unwrap_or(""),
                track.file_name()
            );
            self.buf.clear();
            let haystack = Utf32Str::new(&combined, &mut self.buf);
            if let Some(score) = pattern.score(haystack, &mut self.matcher) {
                let title_indices = self.collect_token_indices(&tokens, &track.title);
                let artist_indices = self.collect_token_indices(&tokens, &track.artist);
                let album_indices = self.collect_token_indices(&tokens, &track.album);
                hits.push(SearchHit {
                    index,
                    score,
                    title_indices,
                    artist_indices,
                    album_indices,
                });
            }
        }

        hits.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.index.cmp(&b.index)));
        hits
    }

    /// Searches a list of labels (e.g. artist names or album names).
    pub fn search_labels(&mut self, query: &str, labels: &[&str]) -> Vec<LabelHit> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return labels
                .iter()
                .enumerate()
                .map(|(index, _)| LabelHit {
                    index,
                    score: 0,
                    indices: Vec::new(),
                })
                .collect();
        }

        let pattern = Pattern::parse(trimmed, CaseMatching::Ignore, Normalization::Smart);
        let mut hits = Vec::new();

        for (index, label) in labels.iter().enumerate() {
            self.buf.clear();
            let haystack = Utf32Str::new(label, &mut self.buf);
            let mut indices = Vec::new();
            if let Some(score) = pattern.indices(haystack, &mut self.matcher, &mut indices) {
                indices.sort_unstable();
                indices.dedup();
                hits.push(LabelHit {
                    index,
                    score,
                    indices,
                });
            }
        }

        hits.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.index.cmp(&b.index)));
        hits
    }

    fn collect_token_indices(&mut self, tokens: &[Atom], text: &str) -> Vec<u32> {
        let mut all = Vec::new();
        for atom in tokens {
            self.buf.clear();
            let haystack = Utf32Str::new(text, &mut self.buf);
            let mut tmp = Vec::new();
            if atom.indices(haystack, &mut self.matcher, &mut tmp).is_some() {
                all.extend(tmp);
            }
        }
        all.sort_unstable();
        all.dedup();
        all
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
            track_number: None,
            disc_number: None,
            duration_secs: 200,
            codec: None,
            bitrate: None,
            file_size: 1000,
            modified_unix: 0,
        }
    }

    #[test]
    fn finds_coldplay_yellow_with_abbreviation() {
        let tracks = vec![
            track(1, "Fix You", "Coldplay", "X&Y"),
            track(2, "Yellow", "Coldplay", "Parachutes"),
            track(3, "Time", "Pink Floyd", "Dark Side"),
        ];
        let mut searcher = FuzzySearcher::new();
        let hits = searcher.search_tracks("cpl ylw", &tracks);
        assert!(!hits.is_empty());
        assert_eq!(hits[0].index, 1);
        assert!(!hits[0].title_indices.is_empty());
        assert!(!hits[0].artist_indices.is_empty());
    }
}
