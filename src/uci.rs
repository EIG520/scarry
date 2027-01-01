use std::time::Instant;

use crate::{
    board::{
        bitboard::BitBoard,
        moves::letter_to_col,
        position::{AnyPosition, Board},
    },
    engine::{search::Searcher, ttable::TTable},
};

#[derive(Default)]
pub struct UCIHandler {
    board: Board,
    tt: TTable,

    wtime: u128,
    btime: u128,
    softnodes: Option<u128>,
    run_search: bool,

    option_name: String,
    option_value: String,
}

impl UCIHandler {
    pub fn handle_loop(&mut self) {
        let mut inp;

        loop {
            inp = String::new();
            let _ = std::io::stdin().read_line(&mut inp);
            let mut sep_inp = inp.split_whitespace();

            if self.handle_once(&mut sep_inp) {
                break;
            }
        }
    }

    pub fn handle_once<'a, T: Iterator<Item = &'a str>>(&mut self, inp: &mut T) -> bool {
        match &inp.next() {
            Some("position") => {
                self.handle_position(inp);
            }
            Some("d") => {
                println!("{}", self.board);
                println!("upcoming_repetition: {}", self.board.upcoming_repetition());
                println!("eval: {}", self.board.regen_eval());
            }
            Some("go") => self.handle_go::<_, true>(inp),
            Some("isready") => {
                println!("readyok");
            }
            Some("ucinewgame") => {}
            Some("quit") => return true,
            Some("bench") => self.handle_bench(),
            Some("uci") => {
                println!(
                    "id name Scarry\nid author Evan Guerra (ZTS439/EIG520)\n\noption name Hash type spin default 1 min 1 max 9999999\noption name Threads type spin default 1 min 1 max 1\nuciok"
                )
            }
            Some("setoption") => self.handle_setoption(inp),
            _ => {
                println!("info command not recognized");
            }
        }

        false
    }

    pub fn handle_position<'a, T: Iterator<Item = &'a str>>(&mut self, inp: &mut T) {
        match inp.next() {
            Some("startpos") => self.board = Board::default(),
            Some("fen") => {
                self.handle_fen(inp);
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

    pub fn handle_setoption<'a, T: Iterator<Item = &'a str>>(&mut self, inp: &mut T) {
        self.handle_setoption_param(inp);

        match self.option_name.to_lowercase().as_str() {
            "hash" => {
                self.tt.resize(self.option_value.parse::<usize>().expect("failed to read MB value") * 1000000);
            }
            "threads" => {
                println!("info multithreading not yet supported");
            }
            _ => {
                println!("info option name not recognized")
            }
        }
    }

    pub fn handle_setoption_param<'a, T: Iterator<Item = &'a str>>(&mut self, inp: &mut T) {
        match inp.next() {
            Some("name") => {
                self.option_name = inp.next().expect("failed to read setoption name").to_string();
                self.handle_setoption_param(inp);
            }
            Some("value") => {
                self.option_value = inp.next().expect("failed to read setoption value").to_string();
                self.handle_setoption_param(inp);
            }
            Some(s) => {
                println!("Unknown term {s}")
            }
            None => {}
        }
    }

    // todo: not panic on bad fen input. also use fullmove clock
    pub fn handle_fen<'a, T: Iterator<Item = &'a str>>(&mut self, inp: &mut T) {
        let board = inp.next().expect("missing fen");
        let col = inp.next().expect("missing part of fen");
        let castle_rights = inp.next().expect("missing part of fen");
        let mut ep_square = inp.next().expect("missing part of fen").chars();
        let halfmove_clock = inp.next().unwrap_or("0");
        let _fullmove_clock = inp.next();

        let mut white_pieces = BitBoard(0);
        let mut black_pieces = BitBoard(0);
        let mut pawns = BitBoard(0);
        let mut knights = BitBoard(0);
        let mut bishops = BitBoard(0);
        let mut rooks = BitBoard(0);
        let mut queens = BitBoard(0);
        let mut kings = BitBoard(0);

        for (y, row) in board.split('/').rev().enumerate() {
            let mut x = 0;

            for c in row.chars().rev() {
                let sq = BitBoard(1 << (x + 8 * y));

                if let Ok(n) = String::from(c).parse::<usize>() {
                    x += n;
                } else if c.is_uppercase() {
                    white_pieces |= sq;
                    x += 1;
                } else {
                    black_pieces |= sq;
                    x += 1;
                }

                match c.to_lowercase().next() {
                    Some('p') => {
                        pawns |= sq;
                    }
                    Some('n') => {
                        knights |= sq;
                    }
                    Some('b') => {
                        bishops |= sq;
                    }
                    Some('r') => {
                        rooks |= sq;
                    }
                    Some('q') => {
                        queens |= sq;
                    }
                    Some('k') => {
                        kings |= sq;
                    }
                    _ => {}
                }
            }
        }

        let mut mcastle_rights = [false; 4];
        for c in castle_rights.chars() {
            match c {
                'Q' => {
                    mcastle_rights[0] = true;
                }
                'K' => {
                    mcastle_rights[1] = true;
                }
                'q' => {
                    mcastle_rights[2] = true;
                }
                'k' => {
                    mcastle_rights[3] = true;
                }
                '-' => {}
                _ => {
                    println!("info unable to parse castle rights")
                }
            }
        }

        let mut mep_square = BitBoard(0);
        if let Some(c) = ep_square.next()
            && let Some(d) = ep_square.next()
            && let Ok(k) = String::from(d).parse::<usize>()
        {
            mep_square = BitBoard(1 << (8 * (k - 1) + letter_to_col(c) as usize));
        }

        self.board = Board::with_position(AnyPosition::new(
            col.to_lowercase() == "w",
            white_pieces,
            black_pieces,
            [pawns, knights, bishops, rooks, queens, kings],
            mep_square,
            mcastle_rights,
            halfmove_clock.parse().expect("unable to parse half move clock"),
        ));
    }

    pub fn handle_moves<'a, T: Iterator<Item = &'a str>>(&mut self, inp: &mut T) {
        for mv in inp {
            self.board.make_move(self.board.as_internal_move(mv));
        }
    }

    pub fn handle_go<'a, T: Iterator<Item = &'a str>, const ROOT: bool>(&mut self, inp: &mut T) {
        if ROOT {
            self.softnodes = None;
            self.run_search = false;
        }

        match inp.next() {
            Some("perft") => {
                self.board.perft::<true>(
                    inp.next().expect("put number for perft :kappa:").parse().expect("invalid perft number"),
                );
            }
            Some("perftbench") => {
                self.handle_perftbench();
            }
            Some("depth") => {
                self.handle_depth(inp);
            }
            Some("nodes") => {
                self.softnodes = Some(inp.next().expect("no nodecount given").parse().expect("no nodetime given"));
                self.run_search = true;
                self.wtime = 999999999;
                self.btime = 999999999;
                self.handle_go::<_, false>(inp);
            }
            Some("wtime") => {
                self.wtime = inp.next().expect("no wtime given").parse().expect("no wtime given");
                self.run_search = true;
                self.handle_go::<_, false>(inp);
            }
            Some("btime") => {
                self.btime = inp.next().expect("no btime given").parse().expect("no btime given");
                self.run_search = true;
                self.handle_go::<_, false>(inp);
            }
            None => {}
            _ => {
                self.handle_go::<_, false>(inp);
            }
        }

        if self.run_search && ROOT {
            let mut searcher = Searcher::new(self.board.clone(), &self.tt);

            searcher.soft_nodes = self.softnodes;

            searcher.iterative_deepen::<false>(
                if self.board.is_white_to_move() { self.wtime } else { self.btime } / 20,
                100,
            );
        }
    }

    pub fn handle_depth<'a, T: Iterator<Item = &'a str>>(&mut self, inp: &mut T) {
        let mut searcher = Searcher::new(self.board.clone(), &self.tt);
        searcher.search_ms = 99999999;

        if let Some(d_str) = inp.next()
            && let Ok(d) = d_str.parse()
        {
            let timer = Instant::now();

            let res = searcher.search::<true>(d, -99999, 99999, 0);

            println!(
                "info depth {d} nodes {} nps {} score cp {} time {} pv {}",
                searcher.nodes,
                (1000 * searcher.nodes).checked_div(timer.elapsed().as_millis()).unwrap_or_default(),
                res,
                timer.elapsed().as_millis(),
                searcher.best_move.map_or("h9h9".to_string(), |mv| mv.to_string())
            );
        } else {
            println!("info unable to parse depth");
        }
    }

    pub fn handle_bench(&mut self) {
        let suite = include_str!("bench_suite.epd");
        let mut total_nodes = 0;
        let timer = Instant::now();

        for line in suite.lines() {
            let mut it = line.split(';');

            let fen = it.next().unwrap();
            let depth = it.next().unwrap().parse().unwrap();

            self.handle_fen(&mut fen.split_whitespace());

            let mut searcher = Searcher::new(self.board.clone(), &self.tt);

            searcher.iterative_deepen::<true>(99999, depth);

            total_nodes += searcher.nodes;
        }

        println!("{total_nodes} nodes {} nps", 1000 * total_nodes / timer.elapsed().as_millis());
    }

    // test movegen on suite (from Ethereal)
    pub fn handle_perftbench(&mut self) {
        let suite = include_str!("perft_suite.epd");

        let mut passed = 0;
        let mut total = 0;

        for (line, k) in suite.lines().enumerate() {
            let mut it = k.split(';');
            if let Some(fen) = it.next() {
                print!("info {fen}");
                self.handle_fen(&mut fen.split_whitespace());

                for l in it {
                    let mut ite = l.split_whitespace();
                    let nc = ite.next();

                    if let Some(c) = nc
                        && let mut lc = c.chars()
                        && lc.next() == Some('D')
                        && let Ok(p) = lc.as_str().parse()
                    {
                        let nodes = self.board.perft::<false>(p);

                        if let Some(n) = ite.next() {
                            if Ok(nodes) == n.parse() {
                                print!(" ;D{p} P");
                                passed += 1;
                            } else {
                                print!(" ;D{p} FAILED {} {}", nodes, n);
                            }
                        } else {
                            print!("; D{p} COULDN'T READ");
                        }

                        total += 1;
                    }
                }
                println!();
            } else {
                println!("info FEN not found on line {line}");
            }
        }
        println!("info passed {passed} of {total}");
    }
}
