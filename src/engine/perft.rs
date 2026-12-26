use std::time::Instant;

use crate::board::position::Board;

impl Board {
    pub fn perft<const ROOT: bool>(&mut self, depth: usize) -> u128 {
        if depth == 0 {
            return 1;
        }

        let t = if ROOT { Some(Instant::now()) } else { None };

        let mut cnt = 0;
        let mut mvlist = Vec::with_capacity(30);
        self.gen_moves(&mut mvlist);

        // if depth == 1 && !ROOT {
        //     return mvlist.len() as u128;
        // }

        for mv in mvlist {
            if ROOT {
                print!("{mv}: ");
            }

            self.make_move(mv);

            let k = self.perft::<false>(depth - 1);
            cnt += k;

            if ROOT {
                println!("{k}");
            }

            self.undo();
        }

        if ROOT {
            println!(
                "total: {cnt} ({:?}; {:?} n/s)",
                t.unwrap().elapsed(),
                cnt as f32 / t.unwrap().elapsed().as_secs_f32()
            );
        }

        cnt
    }
}
