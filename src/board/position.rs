use std::{
    arch::x86_64::{_blsmsk_u64, _blsr_u64, _pdep_u64, _pext_u64},
    fmt::{Debug, Display},
    marker::PhantomData,
    simd::{
        Simd,
        cmp::{SimdOrd, SimdPartialEq},
        num::SimdUint,
    },
};

use bitintr::Blsi;

use crate::board::{
    basic_movegen::{BRAYS, KINGMOVES, KMOVES, RRAYS, SLIDERS_SEMIALIGNED, pawn_attacks, reverse_as_u8},
    bitboard::BitBoard,
    eval::{Accumulator, HL1_SIZE, NNUE},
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

#[derive(Clone)]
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

    pub fn with_position(p: AnyPosition) -> Self {
        Self { positions: vec![p] }
    }

    pub fn regen_eval(&mut self) -> i32 {
        let last = self.positions.last_mut();

        unpack_maybe_pos!(last p {
            p.gen_eval();

            p.eval
        })
    }

    pub fn incheck(&mut self) -> bool {
        let last = self.positions.last_mut();

        unpack_maybe_pos!(last p {
            p.incheck()
        })
    }

    pub fn cur_position(&mut self) -> &AnyPosition {
        self.positions.last().unwrap()
    }

    pub fn is_white_to_move(&self) -> bool {
        match self.positions.last() {
            Some(AnyPosition::White(_)) => true,
            Some(AnyPosition::Black(_)) => false,
            None => false,
        }
    }

    pub fn upcoming_repetition(&self) -> bool {
        let k = self.positions.len() - 1;
        let curpos = self.positions[k];

        for j in (k.saturating_sub(curpos.hmc())..k.saturating_sub(1)).rev().step_by(2) {
            if curpos.soft_eq(&self.positions[j]) {
                return true;
            }
        }

        false
    }
}

impl Default for Board {
    fn default() -> Self {
        Self { positions: vec![AnyPosition::White(Position::<White>::default())] }
    }
}

impl Display for Board {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.positions.last().unwrap())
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
        unsafe {
            *self = match self {
                AnyPosition::White(p) => {
                    AnyPosition::Black(std::mem::transmute::<Position<White>, Position<Black>>(*p))
                }
                AnyPosition::Black(p) => {
                    AnyPosition::White(std::mem::transmute::<Position<Black>, Position<White>>(*p))
                }
            }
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

    pub fn hmc(&self) -> usize {
        unpack_pos!(self p {
            p.hmc
        })
    }

    pub fn soft_eq(&self, other: &AnyPosition) -> bool {
        unpack_pos!(self p {
            unpack_pos!(other q {
                p.soft_eq(q)
            })
        })
    }

    pub fn zobrist(&self) -> BitBoard {
        unpack_pos!(self p {
            p.zobrist()
        })
    }

    pub fn new(
        is_white: bool,
        white_pieces: BitBoard,
        black_pieces: BitBoard,
        pieces_boards: [BitBoard; 6],
        en_passant: BitBoard,
        castle_rights: [bool; 4],
        hmc: usize,
    ) -> Self {
        if is_white {
            AnyPosition::White(Position::<White>::new(
                white_pieces,
                black_pieces,
                pieces_boards,
                en_passant,
                castle_rights,
                hmc,
            ))
        } else {
            AnyPosition::Black(Position::<Black>::new(
                white_pieces,
                black_pieces,
                pieces_boards,
                en_passant,
                castle_rights,
                hmc,
            ))
        }
    }
}

impl Display for AnyPosition {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        unpack_pos!(self p {
            for i in (0..64).rev() {
                let s = match (p.piece_on_square(i), p.white_pieces().0 & (1 << i) != 0) {
                    (Pawn, true) => "P",
                    (Knight, true) => "N",
                    (Bishop, true) => "B",
                    (Rook, true) => "R",
                    (Queen, true) => "Q",
                    (King, true) => "K",
                    (Pawn, false) => "p",
                    (Knight, false) => "n",
                    (Bishop, false) => "b",
                    (Rook, false) => "r",
                    (Queen, false) => "q",
                    (King, false) => "k",
                    (PieceType::None, _) => "."
                };

                write!(f, "{s}")?;

                if i % 8 == 0 {
                    writeln!(f)?;
                }
            }
        });

        Ok(())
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

    white_accumulator: Accumulator,
    black_accumulator: Accumulator,
    eval: i32,

    zobrist_hash: BitBoard,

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
            white_accumulator: Accumulator::default(),
            black_accumulator: Accumulator::default(),
            eval: 0,
            hmc: 0,
            zobrist_hash: BitBoard(0),
            zst493: PhantomData,
        };
        k.populate_sight();
        k.populate_accumulators();
        k.generate_zobrist::<false>();
        k
    }
}

impl<Col: PosColor> Position<Col> {
    // Makes a move without swapping color
    pub fn make_move(&mut self, mv: Move) {
        // println!("{}", self.white_pieces);
        // println!("{}", self.black_pieces);
        self.update_zobrist_en_passant();
        self.update_zobrist_castle_rights();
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

            self.update_accumulators_piece_removed::<Col>(cpt, mv.to_sq().trailing_zeros() as usize);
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

        self.update_seen_sight::<Col>(mv.from_sq(), mv.to_sq());

        self.update_accumulators_piece_added::<Col::NextColor>(pt, mv.to_sq().trailing_zeros() as usize);
        self.update_accumulators_piece_removed::<Col::NextColor>(pt, mv.from_sq().trailing_zeros() as usize);

        match mv.flag() {
            MoveFlag::PawnDoublePush => self.en_passant = self.pawn_push::<Col::NextColor>(BitBoard(mv.from_sq())),
            MoveFlag::EnPassant => {
                let asq = self.pawn_push::<Col>(BitBoard(mv.to_sq()));
                *self.get_bitboard_mut(Pawn) ^= asq;
                *self.pieces_col_mut::<Col>() ^= asq;
                self.populate_sight();
                self.update_accumulators_piece_removed::<Col>(Pawn, asq.0.trailing_zeros() as usize);
            }
            p if p.is_promo() => {
                *self.get_bitboard_mut(mv.promo_type()) |= BitBoard(mv.to_sq());
                *self.get_bitboard_mut(Pawn) ^= BitBoard(mv.to_sq());
                self.populate_sight();
                self.update_accumulators_piece_removed::<Col::NextColor>(pt, mv.to_sq().trailing_zeros() as usize);
                self.update_accumulators_piece_added::<Col::NextColor>(
                    mv.promo_type(),
                    mv.to_sq().trailing_zeros() as usize,
                );
            }
            MoveFlag::Castle => {
                if mv.to_sq() & 0x0F0F0F0F0F0F0F0F != 0 {
                    *self.get_bitboard_mut(Rook) ^= BitBoard((mv.to_sq() >> 1) | (mv.to_sq() << 1));
                    *self.pieces_col_mut::<Col::NextColor>() ^= BitBoard((mv.to_sq() >> 1) | (mv.to_sq() << 1));
                    self.update_accumulators_piece_removed::<Col::NextColor>(
                        Rook,
                        (mv.to_sq() >> 1).trailing_zeros() as usize,
                    );
                    self.update_accumulators_piece_added::<Col::NextColor>(
                        Rook,
                        (mv.to_sq() << 1).trailing_zeros() as usize,
                    );
                } else {
                    *self.get_bitboard_mut(Rook) ^= BitBoard((mv.to_sq() << 2) | (mv.to_sq() >> 1));
                    *self.pieces_col_mut::<Col::NextColor>() ^= BitBoard((mv.to_sq() << 2) | (mv.to_sq() >> 1));
                    self.update_accumulators_piece_removed::<Col::NextColor>(
                        Rook,
                        (mv.to_sq() << 2).trailing_zeros() as usize,
                    );
                    self.update_accumulators_piece_added::<Col::NextColor>(
                        Rook,
                        (mv.to_sq() >> 1).trailing_zeros() as usize,
                    );
                }
                self.populate_sight();
            }
            _ => {}
        }

        self.update_zobrist_castle_rights();
        self.update_zobrist_en_passant();
        self.update_zobrist_color();

        // self.generate_zobrist::<true>();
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
            eval: self.eval,
            white_accumulator: self.white_accumulator,
            black_accumulator: self.black_accumulator,
            zobrist_hash: self.zobrist_hash,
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

    pub fn update_seen_sight<C: PosColor>(&mut self, sq1: u64, sq2: u64) {
        let idxs = [sq1.trailing_zeros() as usize, sq2.trailing_zeros() as usize];

        let ray_rev = Simd::from_array([
            SLIDERS_SEMIALIGNED[idxs[0]][0],
            SLIDERS_SEMIALIGNED[idxs[0]][1],
            SLIDERS_SEMIALIGNED[idxs[0]][2],
            SLIDERS_SEMIALIGNED[idxs[0]][3],
            SLIDERS_SEMIALIGNED[idxs[1]][0],
            SLIDERS_SEMIALIGNED[idxs[1]][1],
            SLIDERS_SEMIALIGNED[idxs[1]][2],
            SLIDERS_SEMIALIGNED[idxs[1]][3],
        ]);

        let ray_norev = Simd::from_array([
            SLIDERS_SEMIALIGNED[idxs[0]][4],
            SLIDERS_SEMIALIGNED[idxs[0]][5],
            SLIDERS_SEMIALIGNED[idxs[0]][6],
            SLIDERS_SEMIALIGNED[idxs[0]][7],
            SLIDERS_SEMIALIGNED[idxs[1]][4],
            SLIDERS_SEMIALIGNED[idxs[1]][5],
            SLIDERS_SEMIALIGNED[idxs[1]][6],
            SLIDERS_SEMIALIGNED[idxs[1]][7],
        ]);

        let attackers = Simd::from_array([
            self.get_bitboard(Bishop).0 | self.get_bitboard(Queen).0,
            self.get_bitboard(Bishop).0 | self.get_bitboard(Queen).0,
            self.get_bitboard(Rook).0 | self.get_bitboard(Queen).0,
            self.get_bitboard(Rook).0 | self.get_bitboard(Queen).0,
            self.get_bitboard(Bishop).0 | self.get_bitboard(Queen).0,
            self.get_bitboard(Bishop).0 | self.get_bitboard(Queen).0,
            self.get_bitboard(Rook).0 | self.get_bitboard(Queen).0,
            self.get_bitboard(Rook).0 | self.get_bitboard(Queen).0,
        ]);

        let blockers = Simd::splat(self.pieces().0);

        let t = blockers & ray_rev;
        let lz = Simd::splat(1u64 << 63) >> (t.leading_zeros().simd_min(Simd::splat(63)));
        let tr = !lz & t;
        let ray_extent = (tr ^ (tr - lz)) & ray_rev;
        let f = attackers & ray_extent;
        let msk = BitBoard(f.simd_ne(Simd::splat(0)).to_bitmask());
        bitloop!(msk {
            let idx = msk.trailing_zeros() as usize;
            self.update_sight_bb::<C, false>(BitBoard(f[idx]), BitBoard(ray_norev[idx]), BitBoard(1u64 << idxs[idx / 4]));
        });

        let t = blockers & ray_norev;
        let rayblsi = ray_norev & (!ray_norev + Simd::splat(1));
        let ray_extent = t ^ (t - rayblsi) & ray_norev;
        let f = attackers & ray_extent;
        let msk = BitBoard(f.simd_ne(Simd::splat(0)).to_bitmask());
        bitloop!(msk {
            let idx = msk.trailing_zeros() as usize;
            self.update_sight_bb::<C, true>(BitBoard(f[idx]), BitBoard(ray_rev[idx]), BitBoard(1u64 << idxs[idx / 4]));
        });
    }

    #[inline(always)]
    fn update_sight_bb<C: PosColor, const NREV: bool>(
        &mut self,
        b: BitBoard,
        inray: BitBoard,
        changed_piece: BitBoard,
    ) {
        let idxi = b.0.trailing_zeros() as usize;
        // Can reuse rays for blocking
        self.can_see[idxi] &= !inray;

        // CANT reuse rays here since king xored out depends on color
        // maybe split by color and sometimes reuse?
        if self.pieces().0 & changed_piece.0 == 0 {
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

    pub fn new(
        white_pieces: BitBoard,
        black_pieces: BitBoard,
        piece_boards: [BitBoard; 6],
        en_passant: BitBoard,
        castle_rights: [bool; 4],
        hmc: usize,
    ) -> Self {
        let mut s = Self {
            white_pieces,
            black_pieces,

            piece_boards,
            can_see: [BitBoard(0); 64],
            en_passant,
            castle_rights,
            checkmask: BitBoard(0xFFFFFFFFFFFFFFFF),
            hmc,
            white_accumulator: Accumulator::default(),
            black_accumulator: Accumulator::default(),
            eval: 0,
            zobrist_hash: BitBoard(0),
            zst493: PhantomData,
        };
        s.populate_sight();
        s.populate_accumulators();
        s.generate_zobrist::<false>();
        s
    }

    pub fn piece_boards(&self) -> [BitBoard; 6] {
        self.piece_boards
    }

    pub fn white_pieces(&self) -> BitBoard {
        self.white_pieces
    }

    pub fn black_pieces(&self) -> BitBoard {
        self.black_pieces
    }

    pub fn set_accumulators(&mut self, white_accum: Accumulator, black_accum: Accumulator) {
        self.white_accumulator = white_accum;
        self.black_accumulator = black_accum;
    }

    pub fn accumulator<C: PosColor>(&self) -> &Accumulator {
        if C::is_white() { &self.white_accumulator } else { &self.black_accumulator }
    }

    pub fn set_eval(&mut self, eval: i32) {
        self.eval = eval;
    }

    pub fn incheck(&mut self) -> bool {
        self.refresh_checkmask();
        self.checkmask() != BitBoard(u64::MAX)
    }

    pub fn soft_eq<C: PosColor>(&self, p: &Position<C>) -> bool {
        self.piece_boards() == p.piece_boards() && self.white_pieces == p.white_pieces
    }

    pub fn update_accumulators_piece_added<C: PosColor>(&mut self, piece_type: PieceType, square: usize) {
        let idx_w = (if C::is_white() { 0 } else { 384 } + 64 * piece_type as usize + square) ^ 7;
        let idx_b = (if C::is_white() { 384 } else { 0 } + 64 * piece_type as usize + square) ^ 63;

        let weights_w = NNUE.feature_weights[idx_w].0;
        let weights_b = NNUE.feature_weights[idx_b].0;

        for i in 0..HL1_SIZE {
            self.white_accumulator.0[i] += weights_w[i];
            self.black_accumulator.0[i] += weights_b[i];
        }

        self.update_zobrist_piece_changed::<C>(piece_type, square);
    }

    pub fn update_accumulators_piece_removed<C: PosColor>(&mut self, piece_type: PieceType, square: usize) {
        let idx_w = (if C::is_white() { 0 } else { 384 } + 64 * piece_type as usize + square) ^ 7;
        let idx_b = (if C::is_white() { 384 } else { 0 } + 64 * piece_type as usize + square) ^ 63;

        let weights_w = NNUE.feature_weights[idx_w].0;
        let weights_b = NNUE.feature_weights[idx_b].0;

        for i in 0..HL1_SIZE {
            self.white_accumulator.0[i] -= weights_w[i];
            self.black_accumulator.0[i] -= weights_b[i];
        }

        self.update_zobrist_piece_changed::<C>(piece_type, square);
    }

    pub fn set_zobrist(&mut self, hash: BitBoard) {
        self.zobrist_hash = hash;
    }

    pub fn zobrist(&self) -> BitBoard {
        self.zobrist_hash
    }

    pub fn zobrist_mut(&mut self) -> &mut BitBoard {
        &mut self.zobrist_hash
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
