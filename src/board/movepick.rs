use crate::board::moves::Move;

pub struct MovePicker {
    movelist: Vec<Move>,
    scorelist: Vec<i32>,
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
    pub fn new(movelist: Vec<Move>) -> Self {
        Self { scorelist: vec![0; movelist.len()], movelist, idx: 0 }
    }

    pub fn score_and_move_tt_move(&mut self, ttmove: Move) {
        for i in 0..self.movelist.len() {
            if self.movelist[i] == ttmove {
                self.movelist[i] = self.movelist[0];
                self.scorelist[i] = self.scorelist[0];
                self.movelist[0] = ttmove;
                self.scorelist[0] = i32::MAX;
            }
        }
    }

    pub fn is_empty(&self) -> bool {
        self.movelist.is_empty()
    }
}
