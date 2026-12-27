use std::{
    arch::x86_64::{_blsmsk_u64, _blsr_u64, _pdep_u64, _pext_u64},
    fmt::{Debug, Display},
    marker::PhantomData,
    simd::{Simd, cmp::SimdOrd, num::SimdUint},
};

use bitintr::Blsi;

use crate::board::{
    basic_movegen::{BRAYS, KINGMOVES, KMOVES, RRAYS, pawn_attacks, reverse_as_u8},
    bitboard::BitBoard,
    moves::{Move, MoveFlag},
    position::PieceType::{Bishop, King, Knight, Pawn, Queen, Rook},
};

#[macro_export]
macro_rules! unpack_maybe_pos {
    ($x:tt$z:tt$y:block) => {
        match $x {
            Some(AnyPosition::White($z)) => $y
            Some(AnyPosition::Black($z)) => $y
            None => {todo!()}
        }
    }
}

#[macro_export]
macro_rules! unpack_pos {
    ($x:tt$z:tt$y:block) => {
        match $x {
            AnyPosition::White($z) => $y
            AnyPosition::Black($z) => $y
        }
    }
}

pub struct Board {
    positions: Vec<AnyPosition>,
}

impl Board {
    pub fn make_move(&mut self, mv: Move) {
        self.positions.extend_from_within((self.positions.len() - 1)..);
        // println!("{}", self.positions.len());
        self.positions.last_mut().expect("empty position list").make_move(mv);
    }

    pub fn gen_moves(&mut self, mvlist: &mut Vec<Move>) {
        self.positions.last_mut().expect("empty position list").gen_moves(mvlist);
    }

    pub fn undo(&mut self) {
        self.positions.pop();
    }

    pub fn as_internal_move(&self, mv: &str) -> Move {
        let last = self.positions.last();

        unpack_maybe_pos!(last p {
            Move::from_chess(p, mv)
        })
    }

    pub fn occupancy(&self) -> BitBoard {
        self.positions.last().expect("empty position list").occupancy()
    }
}

impl Default for Board {
    fn default() -> Self {
        Self { positions: vec![AnyPosition::White(Position::<White>::default())] }
    }
}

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

#[derive(Clone, Copy, PartialEq)]
pub enum PieceType {
    Pawn,
    Knight,
    Bishop,
    Rook,
    Queen,
    King,
    None,
}

// TITLE CARD
#[derive(Clone, Copy)]
pub struct White {}
#[derive(Clone, Copy)]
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

#[derive(Clone, Copy)]
pub enum AnyPosition {
    White(Position<White>),
    Black(Position<Black>),
}

impl AnyPosition {
    pub fn swap_color(&mut self) {
        *self = match self {
            AnyPosition::White(p) => AnyPosition::Black(p.with_opp_color()),
            AnyPosition::Black(p) => AnyPosition::White(p.with_opp_color()),
        }
    }

    pub fn make_move(&mut self, mv: Move) {
        self.swap_color();

        unpack_pos!(self p {
            p.make_move(mv);
        });
    }

    pub fn gen_moves(&mut self, mvlist: &mut Vec<Move>) {
        unpack_pos!(self p {
            p.gen_moves(mvlist);
        })
    }

    pub fn occupancy(&self) -> BitBoard {
        unpack_pos!(self p {
            p.pieces()
        })
    }
}

#[derive(Clone, Copy)]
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
    zst493: PhantomData<Col>,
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
            zst493: PhantomData,
        };
        k.populate_sight();
        k
    }
}

impl<Col: PosColor> Position<Col> {
    // Makes a move without swapping color
    pub fn make_move(&mut self, mv: Move) {
        // println!("{}", self.white_pieces);
        // println!("{}", self.black_pieces);
        self.en_passant = BitBoard(0);
        self.hmc += 1;
        self.checkmask = BitBoard(0xFFFFFFFFFFFFFFFF);

        // TODO: use mailboxes
        let pt = self.piece_on_square(mv.from_sq().trailing_zeros() as usize);

        if mv.is_capture() && mv.flag() != MoveFlag::EnPassant {
            let cpt = self.piece_on_square(mv.to_sq().trailing_zeros() as usize);
            *self.get_bitboard_mut(cpt) ^= BitBoard(mv.to_sq());
            *self.pieces_col_mut::<Col>() ^= BitBoard(mv.to_sq());
            self.hmc = 0;

            if self.queenside_rook_start::<Col>().0 & mv.to_sq() > 0 {
                self.clear_queenside_castle_rights::<Col>();
            }

            if self.kingside_rook_start::<Col>().0 & mv.to_sq() > 0 {
                self.clear_kingside_castle_rights::<Col>();
            }
        }

        *self.get_bitboard_mut(pt) ^= BitBoard(mv.to_sq() | mv.from_sq());
        *self.pieces_col_mut::<Col::NextColor>() ^= BitBoard(mv.to_sq() | mv.from_sq());

        // Incremental attack table updates
        self.clear_sight(mv.to_sq());

        match pt {
            Pawn => {
                if !Col::is_white() {
                    self.populate_white_pawn_sight(mv.to_sq())
                } else {
                    self.populate_black_pawn_sight(mv.to_sq())
                }
                self.hmc = 0;
            }
            Knight => {
                self.can_see[mv.to_sq().trailing_zeros() as usize] =
                    BitBoard(KMOVES[mv.to_sq().trailing_zeros() as usize])
            }
            Bishop => self.populate_bishop_sight_noclear::<Col::NextColor>(mv.to_sq()),
            Rook => {
                self.populate_rook_sight_noclear::<Col::NextColor>(mv.to_sq());

                if self.queenside_rook_start::<Col::NextColor>().0 & mv.from_sq() > 0 {
                    self.clear_queenside_castle_rights::<Col::NextColor>();
                }

                if self.kingside_rook_start::<Col::NextColor>().0 & mv.from_sq() > 0 {
                    self.clear_kingside_castle_rights::<Col::NextColor>();
                }
            }
            Queen => {
                self.populate_bishop_sight_noclear::<Col::NextColor>(mv.to_sq());
                self.populate_rook_sight_noclear::<Col::NextColor>(mv.to_sq())
            }
            King => {
                self.can_see[mv.to_sq().trailing_zeros() as usize] =
                    BitBoard(KINGMOVES[mv.to_sq().trailing_zeros() as usize]);

                self.clear_kingside_castle_rights::<Col::NextColor>();
                self.clear_queenside_castle_rights::<Col::NextColor>();
            }
            PieceType::None => {
                todo!()
            }
        }

        self.update_seen_sight_noreverse::<Col>(mv.from_sq(), mv.to_sq());
        self.update_seen_sight_reverse::<Col>(mv.from_sq(), mv.to_sq());
        // self.update_diag_seen_sight::<Col>(mv.to_sq());
        // self.update_diag_seen_sight::<Col>(mv.from_sq());
        // self.update_rect_seen_sight::<Col>(mv.to_sq());
        // self.update_rect_seen_sight::<Col>(mv.from_sq());

        // println!("{}", mv);
        // println!("{}", self.pieces());

        // println!("{}", self.get_bitboard(Pawn));
        match mv.flag() {
            MoveFlag::PawnDoublePush => self.en_passant = self.pawn_push::<Col::NextColor>(BitBoard(mv.from_sq())),
            MoveFlag::EnPassant => {
                let asq = self.pawn_push::<Col>(BitBoard(mv.to_sq()));
                *self.get_bitboard_mut(Pawn) ^= asq;
                *self.pieces_col_mut::<Col>() ^= asq;
                self.populate_sight();
            }
            p if p.is_promo() => {
                *self.get_bitboard_mut(mv.promo_type()) |= BitBoard(mv.to_sq());
                *self.get_bitboard_mut(Pawn) ^= BitBoard(mv.to_sq());
                self.populate_sight();
            }
            MoveFlag::Castle => {
                if mv.to_sq() & 0x0F0F0F0F0F0F0F0F != 0 {
                    *self.get_bitboard_mut(Rook) ^= BitBoard((mv.to_sq() >> 1) | (mv.to_sq() << 1));
                } else {
                    *self.get_bitboard_mut(Rook) ^= BitBoard((mv.to_sq() << 2) | (mv.to_sq() >> 1));
                }
                self.populate_sight();
            }
            _ => {}
        }
    }

    pub fn with_opp_color(&self) -> Position<Col::NextColor> {
        Position {
            white_pieces: self.white_pieces,
            black_pieces: self.black_pieces,
            piece_boards: self.piece_boards,
            can_see: self.can_see,
            en_passant: self.en_passant,
            castle_rights: self.castle_rights,
            hmc: self.hmc,
            checkmask: self.checkmask,
            zst493: PhantomData,
        }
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

        let bb = self.get_bitboard_col::<Col>(Bishop);
        bitloop!(bb {
            self.clear_sight(bb.blsi());
            self.populate_bishop_sight_noclear::<Col>(bb.blsi());
        });

        let bb = self.get_bitboard_col::<Col::NextColor>(Bishop);
        bitloop!(bb {
            self.clear_sight(bb.blsi());
            self.populate_bishop_sight_noclear::<Col::NextColor>(bb.blsi());
        });

        let bb = self.get_bitboard_col::<Col>(Rook);
        bitloop!(bb {
            self.clear_sight(bb.blsi());
            self.populate_rook_sight_noclear::<Col>(bb.blsi());
        });

        let bb = self.get_bitboard_col::<Col::NextColor>(Rook);
        bitloop!(bb {
            self.clear_sight(bb.blsi());
            self.populate_rook_sight_noclear::<Col::NextColor>(bb.blsi());
        });

        let bb = self.get_bitboard_col::<Col>(Queen);
        bitloop!(bb {
            self.clear_sight(bb.blsi());
            self.populate_bishop_sight_noclear::<Col>(bb.blsi());
            self.populate_rook_sight_noclear::<Col>(bb.blsi());
        });

        let bb = self.get_bitboard_col::<Col::NextColor>(Queen);
        bitloop!(bb {
            self.clear_sight(bb.blsi());
            self.populate_bishop_sight_noclear::<Col::NextColor>(bb.blsi());
            self.populate_rook_sight_noclear::<Col::NextColor>(bb.blsi());
        });

        let bb = self.get_bitboard(King);
        bitloop!(bb {
            let idx = bb.trailing_zeros() as usize;
            self.can_see[idx] = BitBoard(KINGMOVES[idx]);
        });
    }

    pub fn populate_sight_checked(&mut self) {
        // Split pawns by color cause im evil
        let bb = self.get_bitboard(Pawn) & self.white_pieces;
        bitloop!(bb {
            let k = self.can_see[bb.blsi().trailing_zeros() as usize];
            self.populate_white_pawn_sight(bb.blsi());
            assert_eq!(k, self.can_see[bb.blsi().trailing_zeros() as usize]);
        });

        let bb = self.get_bitboard(Pawn) & self.black_pieces;
        bitloop!(bb {
            let k = self.can_see[bb.blsi().trailing_zeros() as usize];
            self.populate_black_pawn_sight(bb.blsi());
            assert_eq!(k, self.can_see[bb.blsi().trailing_zeros() as usize]);
        });

        let bb = self.get_bitboard(Knight);
        bitloop!(bb {
            let k = self.can_see[bb.blsi().trailing_zeros() as usize];
            let idx = bb.trailing_zeros() as usize;
            self.can_see[idx] = BitBoard(KMOVES[idx]);
            assert_eq!(k, self.can_see[bb.blsi().trailing_zeros() as usize]);
        });

        let bb = self.get_bitboard_col::<Col>(Bishop);
        bitloop!(bb {
            let k = self.can_see[bb.blsi().trailing_zeros() as usize];
            self.clear_sight(bb.blsi());
            self.populate_bishop_sight_noclear::<Col>(bb.blsi());
            assert_eq!(k, self.can_see[bb.blsi().trailing_zeros() as usize]);
        });

        let bb = self.get_bitboard_col::<Col::NextColor>(Bishop);
        bitloop!(bb {
            let k = self.can_see[bb.blsi().trailing_zeros() as usize];
            self.clear_sight(bb.blsi());
            self.populate_bishop_sight_noclear::<Col::NextColor>(bb.blsi());
            assert_eq!(k, self.can_see[bb.blsi().trailing_zeros() as usize]);
        });

        let bb = self.get_bitboard_col::<Col>(Rook);
        bitloop!(bb {
            let k = self.can_see[bb.blsi().trailing_zeros() as usize];
            self.clear_sight(bb.blsi());
            self.populate_rook_sight_noclear::<Col>(bb.blsi());
            assert_eq!(k, self.can_see[bb.blsi().trailing_zeros() as usize]);
        });

        let bb = self.get_bitboard_col::<Col::NextColor>(Rook);
        bitloop!(bb {
            let k = self.can_see[bb.blsi().trailing_zeros() as usize];
            self.clear_sight(bb.blsi());
            self.populate_rook_sight_noclear::<Col::NextColor>(bb.blsi());
            assert_eq!(k, self.can_see[bb.blsi().trailing_zeros() as usize]);
        });

        let bb = self.get_bitboard_col::<Col>(Queen);
        bitloop!(bb {
            let k = self.can_see[bb.blsi().trailing_zeros() as usize];
            self.clear_sight(bb.blsi());
            self.populate_bishop_sight_noclear::<Col>(bb.blsi());
            self.populate_rook_sight_noclear::<Col>(bb.blsi());
            assert_eq!(k, self.can_see[bb.blsi().trailing_zeros() as usize]);
        });

        let bb = self.get_bitboard_col::<Col::NextColor>(Queen);
        bitloop!(bb {
            let k = self.can_see[bb.blsi().trailing_zeros() as usize];
            self.clear_sight(bb.blsi());
            self.populate_bishop_sight_noclear::<Col::NextColor>(bb.blsi());
            self.populate_rook_sight_noclear::<Col::NextColor>(bb.blsi());
            assert_eq!(k, self.can_see[bb.blsi().trailing_zeros() as usize]);
        });

        let bb = self.get_bitboard(King);
        bitloop!(bb {
            let k = self.can_see[bb.blsi().trailing_zeros() as usize];
            let idx = bb.trailing_zeros() as usize;
            self.can_see[idx] = BitBoard(KINGMOVES[idx]);
            assert_eq!(k, self.can_see[bb.blsi().trailing_zeros() as usize]);
        });
    }

    pub fn populate_white_pawn_sight(&mut self, sq: u64) {
        let idx = sq.trailing_zeros() as usize;
        self.can_see[idx] = pawn_attacks::<White>(BitBoard(sq));
    }

    pub fn populate_black_pawn_sight(&mut self, sq: u64) {
        let idx = sq.trailing_zeros() as usize;
        self.can_see[idx] = pawn_attacks::<Black>(BitBoard(sq));
    }

    pub fn clear_sight(&mut self, sq: u64) {
        self.can_see[sq.trailing_zeros() as usize] = BitBoard(0);
    }

    pub fn populate_bishop_sight_noclear<C: PosColor>(&mut self, sq: u64) {
        let idx = sq.trailing_zeros() as usize;
        self.can_see[idx] |= self.get_ray_extent::<C, false>(BitBoard(BRAYS[0][idx]))
            | self.get_ray_extent::<C, true>(BitBoard(BRAYS[1][idx]))
            | self.get_ray_extent::<C, true>(BitBoard(BRAYS[2][idx]))
            | self.get_ray_extent::<C, false>(BitBoard(BRAYS[3][idx]));
    }

    pub fn populate_rook_sight_noclear<C: PosColor>(&mut self, sq: u64) {
        let idx = sq.trailing_zeros() as usize;
        self.can_see[idx] |= self.get_ray_extent::<C, false>(BitBoard(RRAYS[0][idx]))
            | self.get_ray_extent::<C, true>(BitBoard(RRAYS[1][idx]))
            | self.get_ray_extent::<C, true>(BitBoard(RRAYS[2][idx]))
            | self.get_ray_extent::<C, false>(BitBoard(RRAYS[3][idx]));
    }

    pub fn update_seen_sight_reverse<C: PosColor>(&mut self, sq1: u64, sq2: u64) {
        let idx1 = sq1.trailing_zeros() as usize;
        let idx2 = sq2.trailing_zeros() as usize;

        let ray = Simd::from_array([
            BRAYS[1][idx1],
            BRAYS[2][idx1],
            RRAYS[1][idx1],
            RRAYS[2][idx1],
            BRAYS[1][idx2],
            BRAYS[2][idx2],
            RRAYS[1][idx2],
            RRAYS[2][idx2],
        ]);

        let blockers = Simd::splat(self.pieces().0);

        let t = blockers & ray;
        let lz = Simd::splat(1u64 << 63) >> (t.leading_zeros().simd_min(Simd::splat(63)));
        let tr = !lz & t;
        let ray_extent = (tr ^ (tr - lz)) & ray;

        let t = Simd::from_array([
            self.get_bitboard(Bishop).0 | self.get_bitboard(Queen).0,
            self.get_bitboard(Bishop).0 | self.get_bitboard(Queen).0,
            self.get_bitboard(Rook).0 | self.get_bitboard(Queen).0,
            self.get_bitboard(Rook).0 | self.get_bitboard(Queen).0,
            self.get_bitboard(Bishop).0 | self.get_bitboard(Queen).0,
            self.get_bitboard(Bishop).0 | self.get_bitboard(Queen).0,
            self.get_bitboard(Rook).0 | self.get_bitboard(Queen).0,
            self.get_bitboard(Rook).0 | self.get_bitboard(Queen).0,
        ]);

        let f = t & ray_extent;

        if f != Simd::splat(0) {
            self.update_diag_sight_dir_b::<C, 1, false>(BitBoard(f[0]));
            self.update_diag_sight_dir_b::<C, 2, false>(BitBoard(f[1]));
            self.update_rect_sight_dir_b::<C, 1, false>(BitBoard(f[2]));
            self.update_rect_sight_dir_b::<C, 2, false>(BitBoard(f[3]));
            self.update_diag_sight_dir_b::<C, 1, false>(BitBoard(f[4]));
            self.update_diag_sight_dir_b::<C, 2, false>(BitBoard(f[5]));
            self.update_rect_sight_dir_b::<C, 1, false>(BitBoard(f[6]));
            self.update_rect_sight_dir_b::<C, 2, false>(BitBoard(f[7]));
        }
    }

    pub fn update_seen_sight_noreverse<C: PosColor>(&mut self, sq1: u64, sq2: u64) {
        let idx1 = sq1.trailing_zeros() as usize;
        let idx2 = sq2.trailing_zeros() as usize;

        let ray = Simd::from_array([
            BRAYS[0][idx1],
            BRAYS[3][idx1],
            RRAYS[0][idx1],
            RRAYS[3][idx1],
            BRAYS[0][idx2],
            BRAYS[3][idx2],
            RRAYS[0][idx2],
            RRAYS[3][idx2],
        ]);

        let blockers = Simd::splat(self.pieces().0);

        let t = blockers & ray;
        let rayblsi = ray & (!ray + Simd::splat(1));
        let ray_extent = t ^ (t - rayblsi) & ray;

        let t = Simd::from_array([
            self.get_bitboard(Bishop).0 | self.get_bitboard(Queen).0,
            self.get_bitboard(Bishop).0 | self.get_bitboard(Queen).0,
            self.get_bitboard(Rook).0 | self.get_bitboard(Queen).0,
            self.get_bitboard(Rook).0 | self.get_bitboard(Queen).0,
            self.get_bitboard(Bishop).0 | self.get_bitboard(Queen).0,
            self.get_bitboard(Bishop).0 | self.get_bitboard(Queen).0,
            self.get_bitboard(Rook).0 | self.get_bitboard(Queen).0,
            self.get_bitboard(Rook).0 | self.get_bitboard(Queen).0,
        ]);

        let f = t & ray_extent;

        if f != Simd::splat(0) {
            self.update_diag_sight_dir_b::<C, 0, true>(BitBoard(f[0]));
            self.update_diag_sight_dir_b::<C, 3, true>(BitBoard(f[1]));
            self.update_rect_sight_dir_b::<C, 0, true>(BitBoard(f[2]));
            self.update_rect_sight_dir_b::<C, 3, true>(BitBoard(f[3]));
            self.update_diag_sight_dir_b::<C, 0, true>(BitBoard(f[4]));
            self.update_diag_sight_dir_b::<C, 3, true>(BitBoard(f[5]));
            self.update_rect_sight_dir_b::<C, 0, true>(BitBoard(f[6]));
            self.update_rect_sight_dir_b::<C, 3, true>(BitBoard(f[7]));
        }
    }

    #[inline(always)]
    pub fn update_diag_seen_sight<C: PosColor>(&mut self, sq: u64) {
        let idx = sq.trailing_zeros() as usize;

        // self.update_diag_sight_dir::<C, 0, false, true>(idx);
        self.update_diag_sight_dir::<C, 1, true, false>(idx);
        self.update_diag_sight_dir::<C, 2, true, false>(idx);
        // self.update_diag_sight_dir::<C, 3, false, true>(idx);
    }

    fn update_diag_sight_dir<C: PosColor, const DIR: usize, const REV: bool, const NREV: bool>(&mut self, idx: usize) {
        let ray = BitBoard(BRAYS[DIR][idx]);

        let b = self.get_ray_extent::<C, REV>(ray) & (self.get_bitboard(Bishop) | self.get_bitboard(Queen));
        if b.0 != 0 {
            let idxi = b.0.trailing_zeros() as usize;

            let inray = BitBoard(BRAYS[(DIR + 2) % 4][idxi]);
            self.can_see[idxi] &= !inray;
            self.can_see[idxi] |= if (b & (self.pieces_col::<C>())).0 == 0 {
                self.get_ray_extent::<C::NextColor, NREV>(inray)
            } else {
                self.get_ray_extent::<C, NREV>(inray)
            }
        }
    }

    fn update_diag_sight_dir_b<C: PosColor, const DIR: usize, const NREV: bool>(&mut self, b: BitBoard) {
        if b.0 != 0 {
            let idxi = b.0.trailing_zeros() as usize;

            let inray = BitBoard(BRAYS[(DIR + 2) % 4][idxi]);
            self.can_see[idxi] &= !inray;
            self.can_see[idxi] |= if (b & (self.pieces_col::<C>())).0 == 0 {
                self.get_ray_extent::<C::NextColor, NREV>(inray)
            } else {
                self.get_ray_extent::<C, NREV>(inray)
            }
        }
    }

    #[inline(always)]
    pub fn update_rect_seen_sight<C: PosColor>(&mut self, sq: u64) {
        let idx = sq.trailing_zeros() as usize;

        // self.update_rect_sight_dir::<C, 0, false, true>(idx);
        self.update_rect_sight_dir::<C, 1, true, false>(idx);
        self.update_rect_sight_dir::<C, 2, true, false>(idx);
        // self.update_rect_sight_dir::<C, 3, false, true>(idx);
    }

    fn update_rect_sight_dir<C: PosColor, const DIR: usize, const REV: bool, const NREV: bool>(&mut self, idx: usize) {
        let ray = BitBoard(RRAYS[DIR][idx]);

        let b = self.get_ray_extent::<C, REV>(ray) & (self.get_bitboard(Rook) | self.get_bitboard(Queen));
        if b.0 != 0 {
            let idxi = b.0.trailing_zeros() as usize;

            let inray = BitBoard(RRAYS[(DIR + 2) % 4][idxi]);
            self.can_see[idxi] &= !inray;
            self.can_see[idxi] |= if (b & (self.pieces_col::<C>())).0 == 0 {
                self.get_ray_extent::<C::NextColor, NREV>(inray)
            } else {
                self.get_ray_extent::<C, NREV>(inray)
            }
        }
    }

    fn update_rect_sight_dir_b<C: PosColor, const DIR: usize, const NREV: bool>(&mut self, b: BitBoard) {
        if b.0 != 0 {
            let idxi = b.0.trailing_zeros() as usize;

            let inray = BitBoard(RRAYS[(DIR + 2) % 4][idxi]);
            self.can_see[idxi] &= !inray;
            self.can_see[idxi] |= if (b & (self.pieces_col::<C>())).0 == 0 {
                self.get_ray_extent::<C::NextColor, NREV>(inray)
            } else {
                self.get_ray_extent::<C, NREV>(inray)
            }
        }
    }

    pub fn get_bitboard(&self, pt: PieceType) -> BitBoard {
        self.piece_boards[pt as usize]
    }

    pub fn refresh_checkmask(&mut self) {
        self.checkmask = BitBoard(0xFFFFFFFFFFFFFFFF);

        let king = self.get_bitboard(King) & self.pieces_col::<Col>();
        let idx = king.0.trailing_zeros() as usize;

        let diag_sliders = self.get_bitboard(Bishop) | self.get_bitboard(Queen);
        self.update_checkmask(self.get_ray_extent::<Col::NextColor, false>(BitBoard(BRAYS[0][idx])), diag_sliders);
        self.update_checkmask(self.get_ray_extent::<Col::NextColor, true>(BitBoard(BRAYS[1][idx])), diag_sliders);
        self.update_checkmask(self.get_ray_extent::<Col::NextColor, true>(BitBoard(BRAYS[2][idx])), diag_sliders);
        self.update_checkmask(self.get_ray_extent::<Col::NextColor, false>(BitBoard(BRAYS[3][idx])), diag_sliders);

        let rect_sliders = self.get_bitboard(Rook) | self.get_bitboard(Queen);
        self.update_checkmask(self.get_ray_extent::<Col::NextColor, false>(BitBoard(RRAYS[0][idx])), rect_sliders);
        self.update_checkmask(self.get_ray_extent::<Col::NextColor, true>(BitBoard(RRAYS[1][idx])), rect_sliders);
        self.update_checkmask(self.get_ray_extent::<Col::NextColor, true>(BitBoard(RRAYS[2][idx])), rect_sliders);
        self.update_checkmask(self.get_ray_extent::<Col::NextColor, false>(BitBoard(RRAYS[3][idx])), rect_sliders);

        let knight_checker = BitBoard(KMOVES[idx]) & self.get_bitboard(Knight) & self.pieces_col::<Col::NextColor>();
        if knight_checker.0 > 0 {
            self.checkmask &= knight_checker;
        }

        let pawn_checker = if Col::is_white() {
            (king << 9) & BitBoard(0xFEFEFEFEFEFEFEFE) | (king << 7) & BitBoard(0x7F7F7F7F7F7F7F7F)
        } else {
            (king >> 7) & BitBoard(0xFEFEFEFEFEFEFEFE) | (king >> 9) & BitBoard(0x7F7F7F7F7F7F7F7F)
        } & self.get_bitboard(Pawn)
            & self.pieces_col::<Col::NextColor>();
        if pawn_checker.0 > 0 {
            self.checkmask &= pawn_checker;
        }
    }

    fn update_checkmask(&mut self, ray: BitBoard, offenders: BitBoard) {
        let bb = ray & offenders & self.pieces_col::<Col::NextColor>();
        if bb.0 > 0 {
            self.checkmask &= ray;
        }
    }

    pub fn diag_pinmask(&self) -> BitBoard {
        let king = self.get_bitboard(King) & self.pieces_col::<Col>();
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
        let king = self.get_bitboard(King) & self.pieces_col::<Col>();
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
        if xray & offenders & self.pieces_col::<Col::NextColor>() != BitBoard(0) {
            xray
        } else {
            BitBoard(0)
        }
    }

    pub fn checkmask(&self) -> BitBoard {
        self.checkmask
    }

    pub fn get_bitboard_mut(&mut self, pt: PieceType) -> &mut BitBoard {
        &mut self.piece_boards[pt as usize]
    }

    pub fn get_bitboard_col<C: PosColor>(&self, pt: PieceType) -> BitBoard {
        self.get_bitboard(pt) & self.pieces_col::<C>()
    }

    pub fn pieces_col<C: PosColor>(&self) -> BitBoard {
        if C::is_white() { self.white_pieces } else { self.black_pieces }
    }

    pub fn pieces_col_mut<C: PosColor>(&mut self) -> &mut BitBoard {
        if C::is_white() { &mut self.white_pieces } else { &mut self.black_pieces }
    }

    pub fn pieces(&self) -> BitBoard {
        self.white_pieces | self.black_pieces
    }

    pub fn get_ray_extent<C: PosColor, const REV: bool>(&self, ray: BitBoard) -> BitBoard {
        get_ray_extent_blockers::<REV>(ray, self.pieces() ^ self.get_bitboard_col::<C::NextColor>(King))
    }

    pub fn get_xray_extent<const REV: bool>(&self, ray: BitBoard) -> BitBoard {
        get_xray_extent_blockers::<REV>(ray, self.pieces())
    }

    pub fn pawn_push<C: PosColor>(&self, sq: BitBoard) -> BitBoard {
        if C::is_white() { sq << 8 } else { sq >> 8 }
    }

    pub fn pawn_push_sq<C: PosColor>(&self, sq: u16) -> u16 {
        if C::is_white() { sq + 8 } else { sq - 8 }
    }

    pub fn double_push_sq<C: PosColor>(&self, sq: u16) -> u16 {
        if C::is_white() { sq + 16 } else { sq - 16 }
    }

    pub fn pawn_double_push(&self, sq: BitBoard) -> BitBoard {
        if Col::is_white() {
            (sq << 16) & BitBoard(0xFF000000) & !(self.pieces() << 8)
        } else {
            (sq >> 16) & BitBoard(0xFF00000000) & !(self.pieces() >> 8)
        }
    }

    pub fn possible_double_pushes(&self) -> BitBoard {
        if Col::is_white() {
            BitBoard(0xFF00) & !(self.pieces() >> 8) & !(self.pieces() >> 16)
        } else {
            BitBoard(0xFF000000000000) & !(self.pieces() << 8) & !(self.pieces() << 16)
        }
    }

    pub fn attacked_squares(&self) -> BitBoard {
        let mut attacked = BitBoard(0);

        let bb = self.pieces_col::<Col::NextColor>();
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

    pub fn piece_on_square(&self, sqidx: usize) -> PieceType {
        for pt in [Pawn, Knight, Bishop, Rook, Queen, King] {
            if self.get_bitboard(pt).0 & (1 << sqidx) != 0 {
                return pt;
            }
        }

        PieceType::None
    }

    pub fn clear_queenside_castle_rights<C: PosColor>(&mut self) {
        if C::is_white() {
            self.castle_rights[0] = false;
        } else {
            self.castle_rights[2] = false;
        }
    }

    pub fn clear_kingside_castle_rights<C: PosColor>(&mut self) {
        if C::is_white() {
            self.castle_rights[1] = false;
        } else {
            self.castle_rights[3] = false;
        }
    }

    pub fn queenside_rook_start<C: PosColor>(&self) -> BitBoard {
        if C::is_white() { BitBoard(0x80) } else { BitBoard(0x8000000000000000) }
    }

    pub fn kingside_rook_start<C: PosColor>(&self) -> BitBoard {
        if C::is_white() { BitBoard(1) } else { BitBoard(0x0100000000000000) }
    }
}

pub fn get_ray_extent_blockers<const REV: bool>(ray: BitBoard, blockers: BitBoard) -> BitBoard {
    BitBoard(if REV {
        let t = blockers.0 & ray.0;
        let lz = (1u64 << 63).wrapping_shr(t.leading_zeros().clamp(0, 63));
        let tr = !lz & t;

        (tr ^ (tr - lz)) & ray.0
    } else {
        let t = blockers.0 & ray.0;
        (t ^ (t - ray.0.blsi())) & ray.0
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

impl Debug for BitBoard {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for i in 1..=8 {
            writeln!(f, "{:08b}", (self.0 >> (8 * (8 - i))) & 0xFF)?;
        }

        Ok(())
    }
}
