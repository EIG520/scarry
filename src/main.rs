use scarry::board::{
    basic_movegen::{BRAYS, KINGMOVES, KMOVES, RRAYS},
    board::{BitBoard, Position},
};

fn main() {
    let mut p: Position<true> = Position::default();

    let mut movelist = vec![];
    p.gen_moves(&mut movelist);

    for mv in &movelist {
        println!("{} -> {}; {:?}", mv.from_sq().trailing_zeros(), mv.to_sq().trailing_zeros(), mv.flag());
    }
    println!("{}", movelist.len());
}
