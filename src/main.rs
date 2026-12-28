use scarry::uci::UCIHandler;

fn main() {
    let mut uci = UCIHandler::default();

    let args = std::env::args().skip(1).collect::<Vec<String>>();

    if !args.is_empty() {
        uci.handle_once(&mut args.iter().map(|a| a.as_str()));
        return;
    }

    uci.handle_loop();
}
