//! Colors and text styles.

use crate::env::Env;

/// The escape sequences for each style, or empty when colors are off. Colors come
/// from the terminal's 16-color palette, so they follow its theme.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Style {
    /// Bold text.
    pub bold: &'static str,
    /// Dimmed text, for hints and secondary lines.
    pub dim: &'static str,
    /// Swapped foreground and background.
    pub invert: &'static str,
    /// Blue, for the title marker and the filter prompt.
    pub accent: &'static str,
    /// Green, for the installed marker.
    pub green: &'static str,
    /// Yellow, for the message line under the list.
    pub yellow: &'static str,
    /// The bar behind the selected row.
    pub selected: &'static str,
    /// Turns every style above off again.
    pub reset: &'static str,
}

impl Style {
    /// With `color` false, the colors are empty and the selected row is inverted.
    pub fn new(color: bool) -> Style {
        let invert = "\x1b[7m";
        let (accent, green, yellow, selected) = if color {
            ("\x1b[34m", "\x1b[32m", "\x1b[33m", "\x1b[44m\x1b[30m")
        } else {
            ("", "", "", invert)
        };
        Style {
            bold: "\x1b[1m",
            dim: "\x1b[2m",
            invert,
            accent,
            green,
            yellow,
            selected,
            reset: "\x1b[0m",
        }
    }

    /// Colors on unless `NO_COLOR` is set.
    pub(crate) fn from_env(env: &Env) -> Style {
        Style::new(env.get("NO_COLOR").is_none())
    }

    /// One key and what it does, such as `enter copy`.
    pub fn key_hint(&self, key: &str, text: &str) -> String {
        format!(
            "{}{key}{}{} {text}{}",
            self.accent, self.reset, self.dim, self.reset
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colored_bytes() {
        let s = Style::new(true);
        assert_eq!(s.bold, "\x1b[1m");
        assert_eq!(s.dim, "\x1b[2m");
        assert_eq!(s.invert, "\x1b[7m");
        assert_eq!(s.accent, "\x1b[34m");
        assert_eq!(s.green, "\x1b[32m");
        assert_eq!(s.yellow, "\x1b[33m");
        assert_eq!(s.selected, "\x1b[44m\x1b[30m");
        assert_eq!(s.reset, "\x1b[0m");
        assert_eq!(
            s.key_hint("enter", "copy"),
            "\x1b[34menter\x1b[0m\x1b[2m copy\x1b[0m"
        );
    }

    #[test]
    fn plain_bytes() {
        let s = Style::new(false);
        assert_eq!((s.accent, s.green, s.yellow), ("", "", ""));
        assert_eq!(s.selected, "\x1b[7m");
        assert_eq!(s.bold, "\x1b[1m");
        assert_eq!(s.key_hint("q", "quit"), "q\x1b[0m\x1b[2m quit\x1b[0m");
    }

    #[test]
    fn no_color_env() {
        assert_eq!(
            Style::from_env(&Env::from_pairs([("NO_COLOR", "1")])),
            Style::new(false)
        );
        assert_eq!(
            Style::from_env(&Env::from_pairs([("NO_COLOR", "")])),
            Style::new(true)
        );
        assert_eq!(Style::from_env(&Env::default()), Style::new(true));
    }
}
