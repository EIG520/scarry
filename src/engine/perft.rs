use crate::board::board::{Board, PosColor, Position};

// pub fn perft<Col: PosColor, const ROOT: bool>(p: &mut Position<Col>, depth: usize) -> u128 {
//     if depth == 0 { return 1; }

//     let mut cnt = 0;
//     let mut movelist = vec![];
//     p.gen_moves(&mut movelist);

//     for mv in movelist {
//         let mut p2 = p.with_move(mv);

//         let k = perft::<_, false>(&mut p2, depth - 1);

//         if ROOT {
//             println!("{mv}: {k}");
//         }

//         cnt += k;
//     }

//     if ROOT {
//         println!("total: {cnt}");
//     }

//     cnt
// }

impl Board {
    pub fn perft<const ROOT: bool>(&mut self, depth: usize) -> u128 {
        if depth == 0 {
            return 1;
        }

        let mut cnt = 0;
        let mut mvlist = Vec::with_capacity(30);
        self.gen_moves(&mut mvlist);

        if depth == 1 && !ROOT {
            return mvlist.len() as u128;
        }

        for mv in mvlist {
            self.make_move(mv);

            let k = self.perft::<false>(depth - 1);
            cnt += k;

            if ROOT {
                println!("{mv}: {k}");
            }

            self.undo();
        }

        if ROOT {
            println!("total: {cnt}");
        }

        cnt
    }
}
