use crate::board::{bitboard::BitBoard, position::PosColor};

pub const KMOVES: [u64; 64] = knight_moves_lookup();
pub const KINGMOVES: [u64; 64] = king_moves_lookup();
pub const BRAYS: [[u64; 64]; 4] = bishop_rays_lookup();
pub const RRAYS: [[u64; 64]; 4] = rook_rays_lookup();
pub const BRAYS_FULL: [u64; 64] = bishop_rays_full();
pub const RRAYS_FULL: [u64; 64] = rook_rays_full();
pub const REVERSE_BLSMSK_REVERSE: [u8; 256] = reverse_b();
pub const REVERSE_BLSMSK_BLSR_REVERSE: [u8; 256] = reverse_bb();

const fn reverse_b() -> [u8; 256] {
    let mut k = [0; 256];

    let mut i = 0;
    while i < 256 {
        k[i] = (blsmsk((i as u8).reverse_bits() as u64) as u8).reverse_bits();
        i += 1;
    }

    k
}

const fn reverse_bb() -> [u8; 256] {
    let mut k = [0; 256];

    let mut i = 0;
    while i < 256 {
        k[i] = (blsmsk(blsr((i as u8).reverse_bits() as u64)) as u8).reverse_bits();
        i += 1;
    }

    k
}

const fn blsmsk(x: u64) -> u64 {
    x ^ x.wrapping_sub(1)
}

const fn blsr(x: u64) -> u64 {
    x & x.wrapping_sub(1)
}

const fn knight_moves_lookup() -> [u64; 64] {
    let mut k = [0; 64];

    let mut i = 0;
    while i < 64 {
        let x = i % 8;
        let y = i / 8;

        let bb = if x > 0 && y < 6 { 1 << (i + 15) } else { 0 }
            | if x > 1 && y < 7 { 1 << (i + 6) } else { 0 }
            | if x > 1 && y > 0 { 1 << (i - 10) } else { 0 }
            | if x > 0 && y > 1 { 1 << (i - 17) } else { 0 }
            | if x < 7 && y > 1 { 1 << (i - 15) } else { 0 }
            | if x < 6 && y > 0 { 1 << (i - 6) } else { 0 }
            | if x < 6 && y < 7 { 1 << (i + 10) } else { 0 }
            | if x < 7 && y < 6 { 1 << (i + 17) } else { 0 };

        k[i] = bb;
        i += 1;
    }

    k
}

const fn king_moves_lookup() -> [u64; 64] {
    let mut k = [0; 64];

    let mut i = 0;
    while i < 64 {
        let x = i % 8;
        let y = i / 8;

        let bb = if x > 0 && y < 7 { 1 << (i + 7) } else { 0 }
            | if x > 0 { 1 << (i - 1) } else { 0 }
            | if x > 0 && y > 0 { 1 << (i - 9) } else { 0 }
            | if y > 0 { 1 << (i - 8) } else { 0 }
            | if y > 0 && x < 7 { 1 << (i - 7) } else { 0 }
            | if x < 7 { 1 << (i + 1) } else { 0 }
            | if x < 7 && y < 7 { 1 << (i + 9) } else { 0 }
            | if y < 7 { 1 << (i + 8) } else { 0 };

        k[i] = bb;
        i += 1;
    }

    k
}

// UR, LR, LL, UL
const fn bishop_rays_lookup() -> [[u64; 64]; 4] {
    let mut k = [[0; 64]; 4];

    let mut i = 0;
    while i < 64 {
        let x = i % 8;
        let y = i / 8;

        let mut bb: u64 = 0;
        let mut x1 = x;
        let mut y1 = y;
        while x1 > 0 && y1 < 7 {
            x1 -= 1;
            y1 += 1;

            bb |= 1 << (8 * y1 + x1);
        }
        k[0][i] = bb;

        bb = 0;
        x1 = x;
        y1 = y;
        while x1 > 0 && y1 > 0 {
            x1 -= 1;
            y1 -= 1;

            bb |= 1 << (8 * y1 + x1);
        }
        k[1][i] = bb;

        bb = 0;
        x1 = x;
        y1 = y;
        while x1 < 7 && y1 > 0 {
            x1 += 1;
            y1 -= 1;

            bb |= 1 << (8 * y1 + x1);
        }
        k[2][i] = bb;

        bb = 0;
        x1 = x;
        y1 = y;
        while x1 < 7 && y1 < 7 {
            x1 += 1;
            y1 += 1;

            bb |= 1 << (8 * y1 + x1);
        }
        k[3][i] = bb;

        i += 1;
    }

    k
}

// U,R,D,L
const fn rook_rays_lookup() -> [[u64; 64]; 4] {
    let mut k = [[0; 64]; 4];

    let mut i = 0;
    while i < 64 {
        let x = i % 8;
        let y = i / 8;

        let mut bb: u64 = 0;
        let mut x1 = x;
        let mut y1 = y;
        while y1 < 7 {
            y1 += 1;

            bb |= 1 << (8 * y1 + x1);
        }
        k[0][i] = bb;

        bb = 0;
        x1 = x;
        y1 = y;
        while x1 > 0 {
            x1 -= 1;

            bb |= 1 << (8 * y1 + x1);
        }
        k[1][i] = bb;

        bb = 0;
        x1 = x;
        y1 = y;
        while y1 > 0 {
            y1 -= 1;

            bb |= 1 << (8 * y1 + x1);
        }
        k[2][i] = bb;

        bb = 0;
        x1 = x;
        y1 = y;
        while x1 < 7 {
            x1 += 1;

            bb |= 1 << (8 * y1 + x1);
        }
        k[3][i] = bb;

        i += 1;
    }

    k
}

const fn bishop_rays_full() -> [u64; 64] {
    let mut k = [0; 64];

    let mut i = 0;
    while i < 64 {
        k[i] = BRAYS[0][i] | BRAYS[1][i] | BRAYS[2][i] | BRAYS[3][i];
        i += 1;
    }

    k
}

const fn rook_rays_full() -> [u64; 64] {
    let mut k = [0; 64];

    let mut i = 0;
    while i < 64 {
        k[i] = RRAYS[0][i] | RRAYS[1][i] | RRAYS[2][i] | RRAYS[3][i];
        i += 1;
    }

    k
}

pub fn pawn_attacks<Col: PosColor>(sq: BitBoard) -> BitBoard {
    if Col::is_white() {
        (sq << 9) & BitBoard(0xFEFEFEFEFEFEFEFE) | (sq << 7) & BitBoard(0x7F7F7F7F7F7F7F7F)
    } else {
        (sq >> 7) & BitBoard(0xFEFEFEFEFEFEFEFE) | (sq >> 9) & BitBoard(0x7F7F7F7F7F7F7F7F)
    }
}

pub fn guessed_possible_pawn_attacks<Col: PosColor>(bb: BitBoard) -> BitBoard {
    if Col::is_white() {
        BitBoard((bb.0 << 7) | (bb.0 << 9))
    } else {
        BitBoard((bb.0 >> 7) | (bb.0 >> 9))
    }
}

pub fn pawn_push_mask<Col: PosColor>(bb: BitBoard) -> BitBoard {
    if Col::is_white() { BitBoard(bb.0 >> 8) } else { BitBoard(bb.0 << 8) }
}

pub fn double_push_mask<Col: PosColor>(bb: BitBoard) -> BitBoard {
    if Col::is_white() { BitBoard(bb.0 >> 16) } else { BitBoard(bb.0 << 16) }
}

pub fn promo_froms<Col: PosColor>() -> BitBoard {
    if Col::is_white() { BitBoard(0x00FF000000000000) } else { BitBoard(0xFF00) }
}
