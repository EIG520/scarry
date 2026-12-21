use derive_more::Eq;

// Layout: 0000 000000 000000
//         flag to     from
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
    pub fn from_sq(&self) -> u64 {
        1 << (self.data & 0b111111)
    }

    pub fn to_sq(&self) -> u64 {
        1 << ((self.data >> 6) & 0b111111)
    }

    pub fn flag(&self) -> MoveFlag {
        unsafe { core::mem::transmute((self.data >> 12) as u8) }
    }

    pub fn new(from: u16, to: u16, flag: MoveFlag) -> Self {
        Self { data: from | (to << 6) | ((flag as u16) << 12) }
    }

    pub fn is_capture(&self) -> bool {
        (self.data >> 12) as u8 & 1 == 1
    }
}
