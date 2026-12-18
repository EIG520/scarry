use scarry::board::{
    basic_movegen::{BRAYS, KMOVES, RRAYS},
    board::BitBoard,
};

fn main() {
    for i in 0..RRAYS[0].len() {
        let bb = RRAYS[0][i] | RRAYS[1][i] | RRAYS[2][i] | RRAYS[3][i];
        println!("{}", BitBoard(bb));
    }
}
