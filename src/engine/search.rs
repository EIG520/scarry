use std::time::Instant;

use crate::board::{moves::Move, position::Board};

pub struct Searcher {
    board: Board,

    pub nodes: u128,
    pub search_best_move: Option<Move>,
    pub best_move: Option<Move>,
    pub soft_nodes: Option<u128>,
    pub search_ms: u128,
    best_eval: i32,
    timer: Instant,
}

impl Searcher {
    pub fn search<const ROOT: bool>(&mut self, depth: usize, mut alpha: i32, beta: i32, ply: usize) -> i32 {
        self.nodes += 1;

        if self.board.upcoming_repetition() && !ROOT {
            return 0;
        }

        if depth == 0 {
            return self.board.regen_eval();
        }

        let mut best_eval = -30000;
        let mut movelist = Vec::with_capacity(30);
        self.board.gen_moves(&mut movelist);

        let incheck = self.board.incheck();

        for &mv in &movelist {
            if self.nodes % 2048 == 0 && self.timer.elapsed().as_millis() > self.search_ms {
                return -999999;
            }

            self.board.make_move(mv);

            let eval = -self.search::<false>(depth - 1, -beta, -alpha, ply + 1);

            if eval > best_eval {
                best_eval = eval;

                if ROOT {
                    self.search_best_move = Some(mv);
                }

                if eval > alpha {
                    alpha = eval;

                    if alpha > beta {
                        self.board.undo();
                        return alpha;
                    }
                }
            }

            self.board.undo();
        }

        if movelist.is_empty() {
            if incheck {
                return ply as i32 - 30000;
            }
            return 0;
        }

        if ROOT && self.timer.elapsed().as_millis() <= self.search_ms {
            self.best_move = self.search_best_move;
            self.best_eval = best_eval;
        }

        best_eval
    }

    pub fn new(board: Board) -> Self {
        Self {
            board,
            nodes: 0,
            soft_nodes: None,
            search_best_move: None,
            best_eval: 0,
            best_move: None,
            search_ms: 0,
            timer: Instant::now(),
        }
    }
}

impl Searcher {
    pub fn iterative_deepen<const HIDDEN: bool>(&mut self, ms: u128, maxdepth: usize) {
        self.search_ms = ms;
        self.nodes = 0;
        self.timer = Instant::now();

        let mut depth = 1;

        while self.timer.elapsed().as_millis() < self.search_ms && depth <= maxdepth {
            if let Some(snodes) = self.soft_nodes
                && self.nodes >= snodes
            {
                break;
            }

            self.search::<true>(depth, -99999, 99999, 0);

            if !HIDDEN {
                println!(
                    "info depth {} nodes {} nps {} score cp {} time {} pv {}",
                    depth,
                    self.nodes,
                    (1000 * self.nodes).checked_div(self.timer.elapsed().as_millis()).unwrap_or_default(),
                    self.best_eval,
                    self.timer.elapsed().as_millis(),
                    self.best_move.map_or("h9h9".to_string(), |mv| mv.to_string())
                );
            }

            depth += 1;
        }

        if !HIDDEN {
            println!("bestmove {}", self.best_move.map_or("h9h9".to_string(), |mv| mv.to_string()));
        }
    }
}
