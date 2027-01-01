use crate::board::{
    bitboard::BitBoard,
    position::{PieceType, PosColor, Position},
};

impl<Col: PosColor> Position<Col> {
    pub fn generate_zobrist<const CHECKED: bool>(&mut self) {
        let mut hash = 0;

        for i in 0..64 {
            let pt = self.piece_on_square(i);
            let col_idx = if (1 << i) & self.white_pieces().0 != 0 { 6 } else { 7 };

            if pt != PieceType::None {
                hash ^= RANDS[64 * pt as usize + i];
                hash ^= RANDS[64 * col_idx + i];
            }
        }

        hash ^= RANDS[512 + self.ep_square().0.trailing_zeros() as usize];

        for i in 0..4 {
            if self.castle_rights()[i] {
                hash ^= RANDS[577 + i];
            }
        }

        if Col::is_white() {
            hash ^= RANDS[581]
        }

        if CHECKED {
            assert_eq!(self.zobrist().0, hash);
        }

        self.set_zobrist(BitBoard(hash));
    }

    pub fn update_zobrist_piece_changed<C: PosColor>(&mut self, pt: PieceType, sq: usize) {
        *self.zobrist_mut() ^=
            BitBoard(RANDS[64 * pt as usize + sq]) ^ BitBoard(RANDS[if C::is_white() { 64 * 6 } else { 64 * 7 } + sq]);
    }

    pub fn update_zobrist_castle_rights(&mut self) {
        let castle_rights = self.castle_rights();
        let hash = self.zobrist_mut();

        for i in 0..4 {
            if castle_rights[i] {
                *hash ^= BitBoard(RANDS[577 + i]);
            }
        }
    }

    pub fn update_zobrist_en_passant(&mut self) {
        let idx = 512 + self.ep_square().0.trailing_zeros() as usize;
        let hash = self.zobrist_mut();

        *hash ^= BitBoard(RANDS[idx]);
    }

    pub fn update_zobrist_color(&mut self) {
        *self.zobrist_mut() ^= BitBoard(RANDS[581]);
    }
}

// 0-383: pieces by type; 384-511: pieces by color; 512-576: en passant; 577-580: castle rights; 581: stm_is_white
const RAND_COUNT: usize = 1024;
const RANDS: [u64; RAND_COUNT] = gen_rands();

pub const fn gen_rands() -> [u64; RAND_COUNT] {
    let mut arr: [u64; RAND_COUNT] = [0; RAND_COUNT];
    let mut seed: u64 = 123456789011;

    let mut i = 0;
    while i < RAND_COUNT {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        arr[i] = seed;
        i += 1;
    }
    arr
}
