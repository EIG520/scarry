use scarry::{
    board::{
        basic_movegen::{BRAYS, KINGMOVES, KMOVES, RRAYS},
        board::{BitBoard, Position, White},
    },
    uci::UCIHandler,
};

fn main() {
    let mut uci = UCIHandler::default();

    uci.handle_once(&mut "go perft 6".split_whitespace());

    // uci.handle_loop();

    // let mut p: Position<White> = Position::default();
    // let mut mvlist = vec![];
    // p.gen_moves(&mut mvlist);

    // println!("{}",mvlist[0]);
    // let mut p2 = p.with_move(mvlist[0]);
    // mvlist = vec![];
    // p2.gen_moves(&mut mvlist);

    // println!("{}",mvlist[0]);
    // let mut p3: Position<White> = p2.with_move(mvlist[0]);
    // mvlist = vec![];
    // p3.gen_moves(&mut mvlist);

    // for mv in &mvlist {
    //     println!("{mv:?}");
    // }

    // println!("{:?}", mvlist.len());

    // println!("{}", perft(&mut p, 3));

    // for i in 0..5 {
    //     println!("perft {i}: {}", perft(&mut p, i));
    // }
}
