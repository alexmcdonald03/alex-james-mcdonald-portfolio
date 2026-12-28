//! Transposition table.

use brasswing_core::Move;

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Bound {
    #[default]
    None,
    /// The true score is at least this.
    Lower,
    /// The true score is at most this.
    Upper,
    Exact,
}

#[derive(Clone, Copy, Default)]
pub struct Entry {
    pub key: u64,
    pub mv: Move,
    pub score: i16,
    pub depth: u8,
    pub bound: Bound,
    generation: u8,
}

pub struct Table {
    entries: Vec<Entry>,
    generation: u8,
}

impl Table {
    pub fn new(megabytes: usize) -> Table {
        let len = (megabytes.max(1) << 20) / std::mem::size_of::<Entry>();
        Table {
            entries: vec![Entry::default(); len],
            generation: 0,
        }
    }

    pub fn clear(&mut self) {
        self.entries.fill(Entry::default());
        self.generation = 0;
    }

    /// Call once per search so that stale entries can be replaced.
    pub fn new_search(&mut self) {
        self.generation = self.generation.wrapping_add(1);
    }

    fn index(&self, key: u64) -> usize {
        // Maps the key uniformly onto a table of any length.
        ((key as u128 * self.entries.len() as u128) >> 64) as usize
    }

    /// The entry for `key`. Its move may come from a colliding position, so the
    /// caller must check it against the legal move list before playing it.
    pub fn probe(&self, key: u64) -> Option<Entry> {
        let e = self.entries[self.index(key)];
        (e.bound != Bound::None && e.key == key).then_some(e)
    }

    pub fn store(&mut self, key: u64, mv: Move, score: i16, depth: u8, bound: Bound) {
        let generation = self.generation;
        let i = self.index(key);
        let e = &mut self.entries[i];
        // Keep a much deeper result for another position from this search.
        if e.key != key && e.generation == generation && e.depth > depth.saturating_add(3) {
            return;
        }
        // A fail-low has no best move; keep the one already known.
        let mv = if mv == Move::NONE && e.key == key {
            e.mv
        } else {
            mv
        };
        *e = Entry {
            key,
            mv,
            score,
            depth,
            bound,
            generation,
        };
    }

    /// Per-mille of the table written during the current search, by sampling.
    pub fn hashfull(&self) -> usize {
        let sample = self.entries.len().min(1000);
        let used = self.entries[..sample]
            .iter()
            .filter(|e| e.bound != Bound::None && e.generation == self.generation)
            .count();
        used * 1000 / sample
    }
}
