// Layout: 0000 000000 000000
//         flag to     from
pub struct Move {
    data: u16,
}

pub enum MoveFlag {
    Normal = 0,
    Capture = 1,
    Promotion = 2,
    CapPromo = 3,
    Castle = 4,
    EnPassant = 5,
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
}

pub enum PieceType {
    Pawn = 0,
    Knight = 1,
    Bishop = 2,
    Rook = 3,
    Queen = 4,
    King = 5,
}
