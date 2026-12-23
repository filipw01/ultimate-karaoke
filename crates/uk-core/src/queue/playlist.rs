use crate::songs::Song;

/// The host's ordered playlist. Manually managed, manually started.
#[derive(Debug, Clone, Default)]
pub struct Playlist {
    items: Vec<Song>,
    active_index: Option<usize>,
    revision: u64,
}

impl Playlist {
    pub fn items(&self) -> &[Song] {
        &self.items
    }

    pub fn active_index(&self) -> Option<usize> {
        self.active_index
    }

    pub fn active_song(&self) -> Option<&Song> {
        self.items.get(self.active_index?)
    }

    /// Goes up with every change: whoever shows or saves the queue compares it.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn add(&mut self, song: Song) {
        self.items.push(song);
        self.revision += 1;
    }

    /// The first entry of this song. False when it is not queued.
    pub fn remove(&mut self, song_id: &str) -> bool {
        let Some(index) = self.index_of(song_id) else { return false };
        self.items.remove(index);
        self.active_index = match self.active_index {
            Some(active) if active >= index => active.checked_sub(1),
            active => active,
        };
        self.revision += 1;
        true
    }

    pub fn move_up(&mut self, song_id: &str) {
        if let Some(index) = self.index_of(song_id)
            && index > 0
        {
            self.swap(index, index - 1);
        }
    }

    pub fn move_down(&mut self, song_id: &str) {
        if let Some(index) = self.index_of(song_id)
            && index + 1 < self.items.len()
        {
            self.swap(index, index + 1);
        }
    }

    fn swap(&mut self, index: usize, other: usize) {
        self.items.swap(index, other);
        self.active_index = self.active_index.map(|active| match active {
            a if a == index => other,
            a if a == other => index,
            a => a,
        });
        self.revision += 1;
    }

    /// `None`, or a song that is not queued: nothing is active.
    pub fn set_active(&mut self, song_id: Option<&str>) {
        self.active_index = song_id.and_then(|id| self.index_of(id));
        self.revision += 1;
    }

    /// The first song after the active one (or the first song when nothing is active).
    pub fn next(&self) -> Option<&Song> {
        self.items.get(self.active_index.map_or(0, |active| active + 1))
    }

    pub fn clear(&mut self) {
        self.items.clear();
        self.active_index = None;
        self.revision += 1;
    }

    fn index_of(&self, song_id: &str) -> Option<usize> {
        self.items.iter().position(|s| s.id == song_id)
    }
}
