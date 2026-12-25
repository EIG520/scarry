use scarry::uci::UCIHandler;

fn main() {
    let mut uci = UCIHandler::default();

    uci.handle_once(&mut "go perft 6".split_whitespace());
}
