use scarry::uci::UCIHandler;

fn main() {
    let mut uci = UCIHandler::default();

    uci.handle_once(&mut "bench".split_whitespace());
}
