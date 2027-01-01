use std::fmt::{Debug, Display};

use crate::board::{
    basic_movegen::KINGMOVES,
    moves::MoveFlag::{
        CapPromoBishop, CapPromoKnight, CapPromoQueen, CapPromoRook, PromoBishop, PromoKnight, PromoQueen, PromoRook,
    },
    position::{
        PieceType::{self, King, Pawn},
        PosColor, Position,
    },
};

// Layout: 0000 000000 000000
//         flag to     from
#[derive(Clone, Copy, PartialEq)]
pub struct Move {
    data: u16,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MoveFlag {
    Normal = 0,
    Capture = 1,
    PromoKnight = 2,
    CapPromoKnight = 3,
    Castle = 4,
    EnPassant = 5,
    PromoBishop = 6,
    CapPromoBishop = 7,
    PawnDoublePush = 8,

    PromoRook = 10,
    CapPromoRook = 11,

    PromoQueen = 14,
    CapPromoQueen = 15,
}

impl Move {
    #[inline(always)]
    pub fn from_sq(&self) -> u64 {
        1 << (self.data & 0b111111)
    }

    #[inline(always)]
    pub fn to_sq(&self) -> u64 {
        1 << ((self.data >> 6) & 0b111111)
    }

    #[inline(always)]
    pub fn flag(&self) -> MoveFlag {
        unsafe { core::mem::transmute((self.data >> 12) as u8) }
    }

    #[inline(always)]
    pub fn new(from: u16, to: u16, flag: MoveFlag) -> Self {
        Self { data: from | (to << 6) | ((flag as u16) << 12) }
    }

    #[inline(always)]
    pub fn is_capture(&self) -> bool {
        (self.data >> 12) as u8 & 1 == 1
    }

    #[inline(always)]
    pub fn is_promo(&self) -> bool {
        (self.data >> 12) as u8 & 3 > 1
    }

    #[inline(always)]
    pub fn promo_type(&self) -> PieceType {
        unsafe { core::mem::transmute((self.data >> 14) as u8 + 1) }
    }

    pub fn from_raw(data: u16) -> Move {
        Move { data }
    }

    pub fn raw(&self) -> u16 {
        self.data
    }

    // TODO include flags
    pub fn to_chess(&self) -> String {
        let from = self.from_sq().trailing_zeros() as u16;
        let to = self.to_sq().trailing_zeros() as u16;

        let flag = String::from(match self.flag() {
            PromoKnight | CapPromoKnight => "n",
            PromoBishop | CapPromoBishop => "b",
            PromoRook | CapPromoRook => "r",
            PromoQueen | CapPromoQueen => "q",
            _ => "",
        });

        format!("{}{}{}{}{}", col_to_letter(from % 8), from / 8 + 1, col_to_letter(to % 8), to / 8 + 1, flag)
    }

    pub fn from_chess<Col: PosColor>(pos: &Position<Col>, s: &str) -> Self {
        let chars: Vec<char> = s.chars().collect();
        if chars.len() < 4 {
            panic!("invalid move entered")
        }

        let sq1x = letter_to_col(chars[0]);
        let sq1y = String::from(chars[1]).parse::<u16>().expect("invalid move entered") - 1;
        let from_sq = sq1y * 8 + sq1x;

        let sq2x = letter_to_col(chars[2]);
        let sq2y = String::from(chars[3]).parse::<u16>().expect("invalid move entered") - 1;
        let to_sq = sq2y * 8 + sq2x;

        let mut flag = MoveFlag::Normal;

        if pos.piece_on_square(from_sq as usize) == Pawn
            && (to_sq == from_sq.wrapping_add(16) || to_sq == from_sq.wrapping_sub(16))
        {
            flag = MoveFlag::PawnDoublePush
        }

        if pos.piece_on_square(from_sq as usize) == Pawn
            && (to_sq == from_sq.wrapping_add(7)
                || to_sq == from_sq.wrapping_add(9)
                || to_sq == from_sq.wrapping_sub(7)
                || to_sq == from_sq.wrapping_sub(9))
        {
            flag = MoveFlag::EnPassant
        }

        if pos.piece_on_square(to_sq as usize) != PieceType::None {
            flag = MoveFlag::Capture
        }

        if chars.len() > 4 {
            flag = match (chars[4], flag == MoveFlag::Capture) {
                ('q', false) => PromoQueen,
                ('r', false) => PromoRook,
                ('b', false) => PromoBishop,
                ('n', false) => PromoKnight,
                ('q', true) => CapPromoQueen,
                ('r', true) => CapPromoRook,
                ('b', true) => CapPromoBishop,
                ('n', true) => CapPromoKnight,
                _ => flag,
            }
        }

        if pos.piece_on_square(from_sq as usize) == King && KINGMOVES[from_sq as usize] & (1 << to_sq) == 0 {
            flag = MoveFlag::Castle
        }

        // println!("{:?}", Self::new(from_sq, to_sq, flag));

        Self::new(from_sq, to_sq, flag)
    }
}

impl MoveFlag {
    #[inline(always)]
    pub fn is_promo(&self) -> bool {
        (*self as u8) & 3 > 1
    }

    #[inline(always)]
    pub fn is_capture(&self) -> bool {
        (*self as u8) & 1 == 1
    }
}

impl Debug for Move {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} -> {} ({:?})", self.from_sq().trailing_zeros(), self.to_sq().trailing_zeros(), self.flag())
    }
}

impl Display for Move {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.to_chess())
    }
}

pub fn letter_to_col(l: char) -> u16 {
    match l {
        'a' => 7,
        'b' => 6,
        'c' => 5,
        'd' => 4,
        'e' => 3,
        'f' => 2,
        'g' => 1,
        'h' => 0,
        _ => {
            panic!("invalid column entered")
        }
    }
}

pub fn col_to_letter(l: u16) -> char {
    match l {
        0 => 'h',
        1 => 'g',
        2 => 'f',
        3 => 'e',
        4 => 'd',
        5 => 'c',
        6 => 'b',
        7 => 'a',
        _ => {
            panic!("invalid column entered")
        }
    }
}
