use std::io::{self, BufRead, Write};

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("start") => println!("{}", 6 * 7),
        Some("compute") => {
            let mut s: i64 = 1;
            for i in 0..200_000 {
                s = (s * 31 + i) % 1_000_000_007;
            }
            println!("{s}");
        }
        Some("filter") => {
            let mut out = io::stdout().lock();
            for line in io::stdin().lock().lines() {
                let line = line.unwrap();
                let text = line.trim();
                if text.starts_with("ERR ") {
                    writeln!(out, "{text}").unwrap();
                }
            }
        }
        _ => panic!("invalid workload"),
    }
}
