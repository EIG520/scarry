use crate::board::{
    moves::Move,
    position::Board,
};

pub struct MovePicker {
    movelist: Vec<Move>,
    idx: usize,
}

impl Iterator for MovePicker {
    type Item = Move;

    fn next(&mut self) -> Option<Self::Item> {
        let mv = self.movelist.get(self.idx).copied();
        self.idx += 1;
        mv
    }
}

impl MovePicker {
    pub fn new() -> Self {
        Self { movelist: Vec::with_capacity(20), idx: 0 }
    }

    pub fn score_and_move_tt_move(&mut self, ttmove: Move) {
        for i in 0..self.movelist.len() {
            if self.movelist[i] == ttmove {
                self.movelist[i] = self.movelist[0];
                self.movelist[0] = ttmove;
            }
        }
    }

    pub fn generate_moves(&mut self, board: &mut Board) {
        board.gen_moves(&mut self.movelist);
    }

    pub fn is_empty(&self) -> bool {
        self.movelist.is_empty()
    }

    pub fn len(&self) -> usize {
        self.movelist.len()
    }
}
