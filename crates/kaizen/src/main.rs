use std::io::{self, BufReader};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let stdin = BufReader::new(io::stdin());
    let mut stdout = io::stdout();
    let code = kaizen::run(&args, stdin, &mut stdout);
    std::process::exit(code);
}
