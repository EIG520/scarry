use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

use crate::board::{moves::Move, position::AnyPosition};

// u64 packing:
// [0; 16] [0; 16] [0; 32]
// unused  move    hash
pub struct TTable {
    entries: Vec<AtomicU64>,
}

impl TTable {
    pub fn probe(&self, pos: &AnyPosition) -> Option<TTEntry> {
        let entry = TTEntry::from_packed(self.entries[self.idx(pos)].load(Relaxed));

        if entry.has_position(pos) { Some(entry) } else { None }
    }

    pub fn store(&self, pos: &AnyPosition, mv: Move) {
        self.entries[self.idx(pos)].store(TTEntry::from_expanded(mv, pos).to_packed(), Relaxed);
    }

    pub fn idx(&self, pos: &AnyPosition) -> usize {
        ((pos.zobrist().0 as u128 * self.entries.len() as u128) >> 64) as usize
    }

    pub fn new(size_bytes: usize) -> Self {
        let entries = size_bytes / 8;

        Self { entries: (0..entries).map(|_| AtomicU64::new(0)).collect() }
    }

    pub fn resize(&mut self, size_bytes: usize) {
        let entries = size_bytes / 8;

        self.entries = (0..entries).map(|_| AtomicU64::new(0)).collect();

        println!("info created new tt with {size_bytes} bytes");
    }
}

impl Default for TTable {
    fn default() -> Self {
        Self::new(1000000)
    }
}

pub struct TTEntry {
    mv: Move,
    hash_rightbits: u32,
}

impl TTEntry {
    pub fn best_move(&self) -> Move {
        self.mv
    }

    pub fn has_position(&self, pos: &AnyPosition) -> bool {
        pos.zobrist().0 & 0xFFFFFFFF == self.hash_rightbits as u64
    }

    pub fn from_expanded(mv: Move, pos: &AnyPosition) -> Self {
        TTEntry { mv, hash_rightbits: (pos.zobrist().0 & 0xFFFFFFFF) as u32 }
    }

    pub fn from_packed(data: u64) -> Self {
        Self { mv: Move::from_raw(((data >> 32) & 0xFFFF) as u16), hash_rightbits: (data & 0xFFFFFFFF) as u32 }
    }

    pub fn to_packed(&self) -> u64 {
        self.hash_rightbits as u64 | (self.mv.raw() as u64) << 32
    }
}

#[derive(Clone, Copy)]
pub enum Bound {
    Lower,
    Upper,
    Exact,
    None,
}
