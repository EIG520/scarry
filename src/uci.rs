use crate::board::board::{self, Board};

#[derive(Default)]
pub struct UCIHandler {
    board: Board,
}

impl UCIHandler {
    pub fn handle_loop(&mut self) {
        let mut inp = String::new();

        loop {
            let _ = std::io::stdin().read_line(&mut inp);
            let mut sep_inp = inp.split_whitespace();

            self.handle_once(&mut sep_inp);
        }
    }

    pub fn handle_once<'a, T: Iterator<Item = &'a str>>(&mut self, inp: &mut T) {
        match &inp.next() {
            Some("position") => {
                println!("handling position");
                self.handle_position(inp);
            }
            Some("d") => {
                println!("{}", self.board.occupancy());
            }
            Some("go") => self.handle_go(inp),
            _ => {
                todo!()
            }
        }
    }

    pub fn handle_position<'a, T: Iterator<Item = &'a str>>(&mut self, inp: &mut T) {
        match inp.next() {
            Some("startpos") => {
                println!("handling star");
                self.board = Board::default()
            }
            _ => {
                todo!()
            }
        }

        match inp.next() {
            Some("moves") => {
                self.handle_moves(inp);
            }
            None => {}
            _ => {
                todo!()
            }
        }
    }

    pub fn handle_moves<'a, T: Iterator<Item = &'a str>>(&mut self, inp: &mut T) {
        while let Some(mv) = inp.next() {
            self.board.make_move(self.board.as_internal_move(mv));
        }
    }

    pub fn handle_go<'a, T: Iterator<Item = &'a str>>(&mut self, inp: &mut T) {
        match inp.next() {
            Some("perft") => {
                self.board.perft::<true>(
                    inp.next().expect("put number for perft :kappa:").parse().expect("invalid perft number"),
                );
            }
            _ => {
                todo!()
            }
        }
    }
}
