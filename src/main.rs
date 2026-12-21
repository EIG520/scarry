use scarry::board::{
    basic_movegen::{BRAYS, KINGMOVES, KMOVES, RRAYS},
    board::{BitBoard, Position, White},
};

fn main() {
    let mut p: Position<White> = Position::default();

    let mut movelist = vec![];
    p.gen_moves(&mut movelist);

    for mv in &movelist {
        println!("{} -> {}; {:?}", mv.from_sq().trailing_zeros(), mv.to_sq().trailing_zeros(), mv.flag());
    }
    println!("{}", movelist.len());
}
