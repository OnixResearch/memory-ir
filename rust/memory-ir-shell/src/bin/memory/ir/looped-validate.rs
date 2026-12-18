//! Bounded stdin/stdout adapter for the typed patch compiler.

use std::io::Read;

fn main() {
    let mut input = Vec::new();
    if let Err(error) = std::io::stdin().take(262_145).read_to_end(&mut input) {
        eprintln!("read-error: {error}");
        std::process::exit(1);
    }
    if input.len() > 262_144 {
        eprintln!("input-too-large");
        std::process::exit(1);
    }
    let Ok(input) = std::str::from_utf8(&input) else {
        eprintln!("input-not-utf8");
        std::process::exit(1);
    };
    println!(
        "{}",
        neural_stream_memory_ir_shell::looped::validation::evaluate(input)
    );
}
