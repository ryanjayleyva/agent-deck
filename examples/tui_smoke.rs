//! A tiny program for the pty smoke tests: `q` exits 0, Ctrl-C exits 1.

use agent_deck::tui::keys::{Key, read_key};
use agent_deck::tui::term::Terminal;

fn main() {
    let Ok(mut term) = Terminal::enter() else {
        std::process::exit(2);
    };
    let (rows, cols) = term.size();
    println!("size {rows}x{cols}");
    let code = loop {
        match read_key(&mut term) {
            Ok(Some(Key::Char('q'))) => break 0,
            Ok(None) => break i32::from(term.signaled()),
            Ok(Some(Key::Char('\u{3}'))) => break 1,
            Ok(Some(Key::Char(c))) => println!("key char {c}"),
            Ok(Some(Key::Up)) => println!("key up"),
            Ok(Some(Key::Down)) => println!("key down"),
            Ok(Some(Key::Escape)) => println!("key escape"),
            Ok(Some(Key::Unknown)) => println!("key unknown"),
            Ok(Some(Key::Resize)) => {
                let (rows, cols) = term.size();
                println!("size {rows}x{cols}");
            }
            Err(_) => break 2,
        }
    };
    term.restore();
    std::process::exit(code);
}
