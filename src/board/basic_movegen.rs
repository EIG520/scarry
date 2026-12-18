pub const KMOVES: [u64; 64] = knight_moves_lookup();
pub const BRAYS: [[u64; 64]; 4] = bishop_rays_lookup();
pub const RRAYS: [[u64; 64]; 4] = rook_rays_lookup();

const fn knight_moves_lookup() -> [u64; 64] {
    let mut k = [0; 64];

    let mut i = 0;
    while i < 64 {
        let mut bb: u64 = 0;
        let x = i % 8;
        let y = i / 8;

        if x > 0 && y < 6 {
            bb |= 1 << (i + 15)
        }
        if x > 1 && y < 7 {
            bb |= 1 << (i + 6)
        }
        if x > 1 && y > 0 {
            bb |= 1 << (i - 10)
        }
        if x > 0 && y > 1 {
            bb |= 1 << (i - 17)
        }
        if x < 7 && y > 1 {
            bb |= 1 << (i - 15)
        }
        if x < 6 && y > 0 {
            bb |= 1 << (i - 6)
        }
        if x < 6 && y < 7 {
            bb |= 1 << (i + 10)
        }
        if x < 7 && y < 6 {
            bb |= 1 << (i + 17)
        }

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
