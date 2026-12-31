use std::time::Instant;

use crate::{
    board::{movepick::MovePicker, moves::Move, position::Board},
    engine::ttable::TTable,
};

pub struct Searcher<'a> {
    board: Board,
    tt: &'a TTable,

    pub nodes: u128,
    pub search_best_move: Option<Move>,
    pub best_move: Option<Move>,
    pub soft_nodes: Option<u128>,
    pub search_ms: u128,
    best_eval: i32,
    timer: Instant,
}

impl<'a> Searcher<'a> {
    pub fn search<const ROOT: bool>(&mut self, depth: usize, mut alpha: i32, beta: i32, ply: usize) -> i32 {
        self.nodes += 1;

        if self.board.upcoming_repetition() && !ROOT {
            return 0;
        }

        if depth == 0 {
            return self.board.regen_eval();
        }

        let mut best_eval = -30000;
        let mut best_move = None;
        let mut movelist = Vec::with_capacity(30);
        self.board.gen_moves(&mut movelist);
        let mut movepick = MovePicker::new(movelist);

        if let Some(entry) = self.tt.probe(self.board.cur_position()) {
            movepick.score_and_move_tt_move(entry.best_move());
        }

        let incheck = self.board.incheck();

        for mv in &mut movepick {
            if self.nodes % 2048 == 0 && self.timer.elapsed().as_millis() > self.search_ms {
                return -30000;
            }

            self.board.make_move(mv);

            let eval = -self.search::<false>(depth - 1, -beta, -alpha, ply + 1);

            if eval > best_eval {
                best_eval = eval;
                best_move = Some(mv);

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

        if movepick.is_empty() {
            if incheck {
                return ply as i32 - 30000;
            }
            return 0;
        }

        self.tt.store(self.board.cur_position(), best_move.unwrap());

        if ROOT && self.timer.elapsed().as_millis() <= self.search_ms {
            self.best_move = self.search_best_move;
            self.best_eval = best_eval;
        }

        best_eval
    }

    pub fn new(board: Board, tt: &'a TTable) -> Self {
        Self {
            board,
            tt,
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

impl<'a> Searcher<'a> {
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
