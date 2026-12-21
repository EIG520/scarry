use std::{
    arch::x86_64::{_blsmsk_u64, _blsr_u64, _pdep_u64, _pext_u64},
    fmt::Display,
};

use bitintr::Blsi;
use derive_more::{BitAnd, BitAndAssign, BitOr, BitOrAssign, BitXor, Eq, Not, Shl, Shr};

use crate::board::{
    basic_movegen::{BRAYS, KINGMOVES, KMOVES, RRAYS, reverse_as_u8},
    board::PieceType::{Bishop, King, Knight, Pawn, Queen, Rook},
    moves::{Move, MoveFlag},
};

#[derive(Clone, Copy, BitAnd, BitOr, BitXor, Not, BitOrAssign, BitAndAssign, Shl, Shr, PartialEq, Eq)]
pub struct BitBoard(pub u64);

#[macro_export]
macro_rules! bitloop {
    ($x:tt$y:block) => {
        let mut $x = $x.0;
        while $x > 0 {
            $y
            $x = $x & ($x - 1);
        }
    }
}

pub enum PieceType {
    Pawn,
    Knight,
    Bishop,
    Rook,
    Queen,
    King,
}

// TITLE CARD
pub struct White {}
pub struct Black {}

pub trait PosColor {
    type NextColor: PosColor;
    fn is_white() -> bool;
    fn new() -> Self;
}

impl PosColor for White {
    type NextColor = Black;
    fn is_white() -> bool {
        true
    }
    fn new() -> Self {
        Self {}
    }
}

impl PosColor for Black {
    type NextColor = White;
    fn is_white() -> bool {
        false
    }
    fn new() -> Self {
        Self {}
    }
}

pub struct Position<Col: PosColor> {
    white_pieces: BitBoard,
    black_pieces: BitBoard,

    piece_boards: [BitBoard; 6],
    can_see: [BitBoard; 64],
    en_passant: BitBoard,
    // white queenside, white kingside, black queenside, black kingside
    castle_rights: [bool; 4],

    hmc: usize,
    checkmask: BitBoard,

    // represents the fact that I am useless
    _zst493: Col,
}

impl<Col: PosColor> Default for Position<Col> {
    fn default() -> Self {
        let mut k = Self {
            white_pieces: BitBoard(0xFFFF),
            black_pieces: BitBoard(0xFFFF000000000000),

            piece_boards: [
                BitBoard(0x00FF00000000FF00),
                BitBoard(0x4200000000000042),
                BitBoard(0x2400000000000024),
                BitBoard(0x8100000000000081),
                BitBoard(0x1000000000000010),
                BitBoard(0x0800000000000008),
            ],
            can_see: [BitBoard(0); 64],
            en_passant: BitBoard(0),
            castle_rights: [true, true, true, true],
            checkmask: BitBoard(0xFFFFFFFFFFFFFFFF),
            hmc: 0,
            _zst493: Col::new(),
        };
        k.populate_sight();
        k
    }
}

impl<Col: PosColor> Position<Col> {
    pub fn with_move(&self, mv: Move) -> Position<Col::NextColor> {
        todo!()
    }

    pub fn get_sight(&self, sq_idx: usize) -> BitBoard {
        self.can_see[sq_idx]
    }

    pub fn populate_sight(&mut self) {
        // Split pawns by color cause im evil
        let bb = self.get_bitboard(Pawn) & self.white_pieces;
        bitloop!(bb {
            self.populate_white_pawn_sight(bb.blsi());
        });

        let bb = self.get_bitboard(Pawn) & self.black_pieces;
        bitloop!(bb {
            self.populate_black_pawn_sight(bb.blsi());
        });

        let bb = self.get_bitboard(Knight);
        bitloop!(bb {
            let idx = bb.trailing_zeros() as usize;
            self.can_see[idx] = BitBoard(KMOVES[idx]);
        });

        let bb = self.get_bitboard(Bishop);
        bitloop!(bb {
            self.clear_sight(bb.blsi());
            self.populate_bishop_sight_noclear(bb.blsi());
        });

        let bb = self.get_bitboard(Bishop);
        bitloop!(bb {
            self.clear_sight(bb.blsi());
            self.populate_bishop_sight_noclear(bb.blsi());
        });

        let bb = self.get_bitboard(Rook);
        bitloop!(bb {
            self.clear_sight(bb.blsi());
            self.populate_rook_sight_noclear(bb.blsi());
        });

        let bb = self.get_bitboard(Queen);
        bitloop!(bb {
            self.clear_sight(bb.blsi());
            self.populate_bishop_sight_noclear(bb.blsi());
            self.populate_rook_sight_noclear(bb.blsi());
        });

        let bb = self.get_bitboard(King);
        bitloop!(bb {
            let idx = bb.trailing_zeros() as usize;
            self.can_see[idx] = BitBoard(KINGMOVES[idx]);
        });
    }

    pub fn populate_white_pawn_sight(&mut self, sq: u64) {
        let idx = sq.trailing_zeros() as usize;
        self.can_see[idx] = BitBoard(sq << 8)
            | BitBoard(sq << 16) & BitBoard(0xFF000000)
            | BitBoard(sq << 9) & BitBoard(0xFEFEFEFEFEFEFEFE)
            | BitBoard(sq << 7) & BitBoard(0x7F7F7F7F7F7F7F7F);
    }

    pub fn populate_black_pawn_sight(&mut self, sq: u64) {
        let idx = sq.trailing_zeros() as usize;
        self.can_see[idx] = BitBoard(sq >> 8)
            | BitBoard(sq >> 16) & BitBoard(0xFF00000000)
            | BitBoard(sq >> 7) & BitBoard(0xFEFEFEFEFEFEFEFE)
            | BitBoard(sq >> 9) & BitBoard(0x7F7F7F7F7F7F7F7F);
    }

    pub fn clear_sight(&mut self, sq: u64) {
        self.can_see[sq.trailing_zeros() as usize] = BitBoard(0);
    }

    pub fn populate_bishop_sight_noclear(&mut self, sq: u64) {
        let idx = sq.trailing_zeros() as usize;
        self.can_see[idx] |= self.get_ray_extent::<false>(BitBoard(BRAYS[0][idx]))
            | self.get_ray_extent::<true>(BitBoard(BRAYS[1][idx]))
            | self.get_ray_extent::<true>(BitBoard(BRAYS[2][idx]))
            | self.get_ray_extent::<false>(BitBoard(BRAYS[3][idx]));
    }

    pub fn populate_rook_sight_noclear(&mut self, sq: u64) {
        let idx = sq.trailing_zeros() as usize;
        self.can_see[idx] |= self.get_ray_extent::<false>(BitBoard(RRAYS[0][idx]))
            | self.get_ray_extent::<true>(BitBoard(RRAYS[1][idx]))
            | self.get_ray_extent::<true>(BitBoard(RRAYS[2][idx]))
            | self.get_ray_extent::<false>(BitBoard(RRAYS[3][idx]));
    }

    pub fn get_bitboard(&self, pt: PieceType) -> BitBoard {
        self.piece_boards[pt as usize]
    }

    pub fn refresh_checkmask(&mut self) {
        self.checkmask = BitBoard(0xFFFFFFFFFFFFFFFF);

        let king = self.get_bitboard(King) & self.cur_pieces();
        let idx = king.0.trailing_zeros() as usize;

        let diag_sliders = self.get_bitboard(Bishop) | self.get_bitboard(Queen);
        self.update_checkmask(self.get_ray_extent::<false>(BitBoard(BRAYS[0][idx])), diag_sliders);
        self.update_checkmask(self.get_ray_extent::<true>(BitBoard(BRAYS[1][idx])), diag_sliders);
        self.update_checkmask(self.get_ray_extent::<true>(BitBoard(BRAYS[2][idx])), diag_sliders);
        self.update_checkmask(self.get_ray_extent::<false>(BitBoard(BRAYS[3][idx])), diag_sliders);

        let rect_sliders = self.get_bitboard(Rook) | self.get_bitboard(Queen);
        self.update_checkmask(self.get_ray_extent::<false>(BitBoard(RRAYS[0][idx])), rect_sliders);
        self.update_checkmask(self.get_ray_extent::<true>(BitBoard(RRAYS[1][idx])), rect_sliders);
        self.update_checkmask(self.get_ray_extent::<true>(BitBoard(RRAYS[2][idx])), rect_sliders);
        self.update_checkmask(self.get_ray_extent::<false>(BitBoard(RRAYS[3][idx])), rect_sliders);

        let knight_checker = BitBoard(KMOVES[idx]) & self.get_bitboard(Knight) & self.opp_pieces();
        if knight_checker.0 > 0 {
            self.checkmask &= knight_checker;
        }

        let pawn_checker = if Col::is_white() {
            (king << 9) & BitBoard(0xFEFEFEFEFEFEFEFE) | (king << 7) & BitBoard(0x7F7F7F7F7F7F7F7F)
        } else {
            (king >> 7) & BitBoard(0xFEFEFEFEFEFEFEFE) | (king >> 9) & BitBoard(0x7F7F7F7F7F7F7F7F)
        } & self.get_bitboard(Pawn)
            & self.opp_pieces();
        if pawn_checker.0 > 0 {
            self.checkmask &= pawn_checker;
        }
    }

    fn update_checkmask(&mut self, ray: BitBoard, offenders: BitBoard) {
        let bb = ray & offenders & self.opp_pieces();
        if bb.0 > 0 {
            self.checkmask = self.checkmask & ray;
        }
    }

    pub fn diag_pinmask(&self) -> BitBoard {
        let king = self.get_bitboard(King) & self.cur_pieces();
        let idx = king.0.trailing_zeros() as usize;

        let mut pinmask = BitBoard(0);
        let offenders = self.get_bitboard(Bishop) | self.get_bitboard(Queen);
        pinmask |= self.pinmask_update(self.get_xray_extent::<false>(BitBoard(BRAYS[0][idx])), offenders);
        pinmask |= self.pinmask_update(self.get_xray_extent::<true>(BitBoard(BRAYS[1][idx])), offenders);
        pinmask |= self.pinmask_update(self.get_xray_extent::<true>(BitBoard(BRAYS[2][idx])), offenders);
        pinmask |= self.pinmask_update(self.get_xray_extent::<false>(BitBoard(BRAYS[3][idx])), offenders);

        pinmask
    }

    pub fn rect_pinmask(&self) -> BitBoard {
        let king = self.get_bitboard(King) & self.cur_pieces();
        let idx = king.0.trailing_zeros() as usize;

        let mut pinmask = BitBoard(0);
        let offenders = self.get_bitboard(Rook) | self.get_bitboard(Queen);
        pinmask |= self.pinmask_update(self.get_xray_extent::<false>(BitBoard(RRAYS[0][idx])), offenders);
        pinmask |= self.pinmask_update(self.get_xray_extent::<true>(BitBoard(RRAYS[1][idx])), offenders);
        pinmask |= self.pinmask_update(self.get_xray_extent::<true>(BitBoard(RRAYS[2][idx])), offenders);
        pinmask |= self.pinmask_update(self.get_xray_extent::<false>(BitBoard(RRAYS[3][idx])), offenders);

        pinmask
    }

    fn pinmask_update(&self, xray: BitBoard, offenders: BitBoard) -> BitBoard {
        if xray & offenders & self.opp_pieces() != BitBoard(0) { xray } else { BitBoard(0) }
    }

    pub fn checkmask(&self) -> BitBoard {
        self.checkmask
    }

    pub fn get_bitboard_mut(&mut self, pt: PieceType) -> &mut BitBoard {
        &mut self.piece_boards[pt as usize]
    }

    pub fn get_bitboard_cur(&self, pt: PieceType) -> BitBoard {
        self.get_bitboard(pt) & self.cur_pieces()
    }

    pub fn get_bitboard_opp(&self, pt: PieceType) -> BitBoard {
        self.get_bitboard(pt) & self.opp_pieces()
    }

    pub fn cur_pieces(&self) -> BitBoard {
        if Col::is_white() { self.white_pieces } else { self.black_pieces }
    }

    pub fn opp_pieces(&self) -> BitBoard {
        if !Col::is_white() { self.white_pieces } else { self.black_pieces }
    }

    pub fn pieces(&self) -> BitBoard {
        self.cur_pieces() | self.opp_pieces()
    }

    pub fn get_ray_extent<const REV: bool>(&self, ray: BitBoard) -> BitBoard {
        get_ray_extent_blockers::<REV>(ray, self.pieces())
    }

    pub fn get_xray_extent<const REV: bool>(&self, ray: BitBoard) -> BitBoard {
        get_xray_extent_blockers::<REV>(ray, self.pieces())
    }

    pub fn pawn_push(&self, sq: BitBoard) -> BitBoard {
        if Col::is_white() { sq << 8 } else { sq >> 8 }
    }

    pub fn pawn_double_push(&self, sq: BitBoard) -> BitBoard {
        if Col::is_white() {
            (sq << 16) & BitBoard(0xFF000000) & !(self.pieces() << 8)
        } else {
            (sq >> 16) & BitBoard(0xFF00000000) & !(self.pieces() >> 8)
        }
    }

    pub fn attacked_squares(&self) -> BitBoard {
        let mut attacked = BitBoard(0);

        let bb = self.opp_pieces();
        bitloop!(bb {
            let sq = bb.trailing_zeros();
            attacked |= self.get_sight(sq as usize);
        });

        attacked
    }

    pub fn castle_rights(&self) -> [bool; 4] {
        self.castle_rights
    }

    pub fn ep_square(&self) -> BitBoard {
        self.en_passant
    }
}

pub fn get_ray_extent_blockers<const REV: bool>(ray: BitBoard, blockers: BitBoard) -> BitBoard {
    BitBoard(unsafe {
        if REV {
            _pdep_u64(reverse_as_u8(_blsmsk_u64(reverse_as_u8(_pext_u64(blockers.0, ray.0)))), ray.0)
        } else {
            _pdep_u64(_blsmsk_u64(_pext_u64(blockers.0, ray.0)), ray.0)
        }
    })
}

pub fn get_xray_extent_blockers<const REV: bool>(ray: BitBoard, blockers: BitBoard) -> BitBoard {
    BitBoard(unsafe {
        if REV {
            _pdep_u64(reverse_as_u8(_blsmsk_u64(_blsr_u64(reverse_as_u8(_pext_u64(blockers.0, ray.0))))), ray.0)
        } else {
            _pdep_u64(_blsmsk_u64(_blsr_u64(_pext_u64(blockers.0, ray.0))), ray.0)
        }
    })
}

impl Display for BitBoard {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for i in 1..=8 {
            writeln!(f, "{:08b}", (self.0 >> (8 * (8 - i))) & 0xFF)?;
        }

        Ok(())
    }
}
