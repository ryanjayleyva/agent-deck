//! The install menu: what to install a missing agent with. State and keys only; the frame
//! is drawn by `render`.

use crate::install::Method;
use crate::tui::keys::Key;

/// The method name of the last row, which opens the agent's install page.
pub const DOCS: &str = "docs";

/// One row: `brew`, `curl` or [`DOCS`], and what it runs (the URL for docs).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuRow {
    pub method: &'static str,
    pub command: String,
}

impl MenuRow {
    /// The name shown in the first column.
    pub fn label(&self) -> &'static str {
        match self.method {
            "brew" => "Homebrew",
            DOCS => "Install page",
            other => other,
        }
    }
}

/// What a key asks of the menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuEvent {
    None,
    Cancel,
    /// Run the row at `Menu::choice`.
    Run,
}

/// The open menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Menu {
    /// The agent's name, for the title.
    pub agent: String,
    pub rows: Vec<MenuRow>,
    /// The highlighted row.
    pub choice: usize,
}

impl Menu {
    /// The install `methods` followed by the docs row for `url`.
    pub fn new(agent: &str, methods: Vec<Method>, url: &str) -> Menu {
        let mut rows: Vec<MenuRow> = methods
            .into_iter()
            .map(|m| MenuRow {
                method: m.name,
                command: m.command,
            })
            .collect();
        rows.push(MenuRow {
            method: DOCS,
            command: url.to_string(),
        });
        Menu {
            agent: agent.to_string(),
            rows,
            choice: 0,
        }
    }

    /// The highlighted row.
    pub fn current(&self) -> Option<&MenuRow> {
        self.rows.get(self.choice)
    }

    /// Act on a key: j/k, the arrows and ctrl+n/ctrl+p move (and stop at the ends), enter
    /// runs, esc and q cancel.
    pub fn handle_key(&mut self, key: &Key) -> MenuEvent {
        match key {
            Key::Char('j' | '\u{e}') | Key::Down => {
                self.choice = (self.choice + 1).min(self.rows.len().saturating_sub(1));
            }
            Key::Char('k' | '\u{10}') | Key::Up => self.choice = self.choice.saturating_sub(1),
            Key::Escape | Key::Char('q') => return MenuEvent::Cancel,
            Key::Char('\n' | '\r') => return MenuEvent::Run,
            _ => {}
        }
        MenuEvent::None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn menu() -> Menu {
        let methods = vec![
            Method {
                name: "brew",
                command: "brew install x".into(),
            },
            Method {
                name: "curl",
                command: "curl -fsSL https://x | bash".into(),
            },
        ];
        Menu::new("X", methods, "https://x.example")
    }

    #[test]
    fn docs_row_comes_last() {
        let m = menu();
        let got: Vec<_> = m
            .rows
            .iter()
            .map(|r| (r.label(), r.command.as_str()))
            .collect();
        assert_eq!(
            got,
            [
                ("Homebrew", "brew install x"),
                ("curl", "curl -fsSL https://x | bash"),
                ("Install page", "https://x.example"),
            ]
        );
        assert_eq!(m.choice, 0);
    }

    #[test]
    fn moving_stops_at_both_ends() {
        let mut m = menu();
        for key in [Key::Char('k'), Key::Up, Key::Char('\u{10}')] {
            assert_eq!(m.handle_key(&key), MenuEvent::None);
            assert_eq!(m.choice, 0);
        }
        for (key, want) in [
            (Key::Char('j'), 1),
            (Key::Down, 2),
            (Key::Char('\u{e}'), 2),
            (Key::Char('j'), 2),
            (Key::Up, 1),
            (Key::Char('k'), 0),
        ] {
            m.handle_key(&key);
            assert_eq!(m.choice, want);
        }
    }

    #[test]
    fn enter_runs_and_esc_or_q_cancel() {
        let mut m = menu();
        assert_eq!(m.handle_key(&Key::Char('\n')), MenuEvent::Run);
        assert_eq!(m.handle_key(&Key::Char('\r')), MenuEvent::Run);
        assert_eq!(m.handle_key(&Key::Escape), MenuEvent::Cancel);
        assert_eq!(m.handle_key(&Key::Char('q')), MenuEvent::Cancel);
    }

    #[test]
    fn other_keys_do_nothing() {
        let mut m = menu();
        for key in [Key::Char('x'), Key::Char('1'), Key::Char('/'), Key::Unknown] {
            assert_eq!(m.handle_key(&key), MenuEvent::None);
        }
        assert_eq!(m, menu());
    }
}
