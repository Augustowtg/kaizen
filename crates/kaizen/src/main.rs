use std::io::{self, BufReader, IsTerminal};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() && io::stdin().is_terminal() && io::stdout().is_terminal() {
        let code = kaizen::tui::run();
        std::process::exit(code);
    }
    let stdin = BufReader::new(io::stdin());
    let mut stdout = io::stdout();
    let code = kaizen::run(&args, stdin, &mut stdout);
    std::process::exit(code);
}
