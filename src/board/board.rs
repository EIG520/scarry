use std::fmt::Display;

use crate::board::moves::Move;

#[derive(Clone, Copy)]
pub struct BitBoard(pub u64);

pub struct Position<const WHITE: bool> {
    white_pieces: BitBoard,
    black_pieces: BitBoard,

    piece_boards: [BitBoard; 6],
    can_see: [BitBoard; 64],
    seen_by: [BitBoard; 64],
    en_passant: BitBoard,

    hmc: usize,
}

impl<const WHITE: bool> Position<WHITE> {
    pub fn make_move(&mut self, mv: Move) {
        todo!();
    }

    pub fn populate_info(&mut self) {
        todo!();
    }

    pub fn cur_pieces(&self) -> BitBoard {
        if WHITE {
            self.white_pieces
        } else {
            self.black_pieces
        }
    }

    pub fn cur_pieces_mut(&mut self) -> &mut u64 {
        if WHITE {
            &mut self.white_pieces.0
        } else {
            &mut self.black_pieces.0
        }
    }

    pub fn opp_pieces(&self) -> BitBoard {
        if !WHITE {
            self.white_pieces
        } else {
            self.black_pieces
        }
    }

    pub fn opp_pieces_mut(&mut self) -> &mut u64 {
        if !WHITE {
            &mut self.white_pieces.0
        } else {
            &mut self.black_pieces.0
        }
    }
}

impl Display for BitBoard {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for i in 1..=8 {
            writeln!(f, "{:08b}", (self.0 >> (8 * (8 - i))) & 0xFF)?;
        }

        Ok(())
    }
}
