//! Split a typed line of arguments the way the shell launcher does: zsh's `${(z)line}`
//! followed by `${(Q)...}`.
//!
//! shortcut: the shell operators `;`, `|`, `&`, `<`, `>`, `(` and `)` are ordinary
//! characters here (zsh makes them words of their own); quote them or not, the agent
//! gets them either way, so upgrade only if someone relies on the split.

use std::fmt;

/// The longest line accepted, in bytes. A pasted blob is refused, not launched.
pub(crate) const MAX_LINE: usize = 4096;

/// Why a line could not be split.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SplitError {
    /// A quote was opened and never closed. The shell would launch with the quote
    /// kept in the word; a launcher is safer asking again.
    UnterminatedQuote,
    /// The line is longer than `MAX_LINE`.
    TooLong,
    /// A NUL byte cannot be part of an argument, so exec would refuse it.
    Nul,
}

impl fmt::Display for SplitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnterminatedQuote => f.write_str("Unterminated quote in the arguments."),
            Self::TooLong => write!(f, "The arguments are longer than {MAX_LINE} bytes."),
            Self::Nul => f.write_str("The arguments cannot contain a NUL byte."),
        }
    }
}

/// Words separated by blanks, with single quotes, double quotes (where a backslash
/// only escapes `"`, `\`, `$` and a backquote) and backslashes outside quotes.
/// A trailing lone backslash is dropped (alone it leaves an empty word), as zsh does.
pub fn split(line: &str) -> Result<Vec<String>, SplitError> {
    if line.len() > MAX_LINE {
        return Err(SplitError::TooLong);
    }
    if line.contains('\0') {
        return Err(SplitError::Nul);
    }
    let (mut words, mut word, mut in_word) = (Vec::new(), String::new(), false);
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match c {
            ' ' | '\t' | '\n' => {
                if in_word {
                    words.push(std::mem::take(&mut word));
                    in_word = false;
                }
                continue;
            }
            '\'' => loop {
                match chars.next() {
                    Some('\'') => break,
                    Some(c) => word.push(c),
                    None => return Err(SplitError::UnterminatedQuote),
                }
            },
            '"' => loop {
                match chars.next() {
                    Some('"') => break,
                    Some('\\') => match chars.clone().next() {
                        Some(n @ ('"' | '\\' | '$' | '`')) => {
                            word.push(n);
                            chars.next();
                        }
                        Some(_) => word.push('\\'),
                        None => return Err(SplitError::UnterminatedQuote),
                    },
                    Some(c) => word.push(c),
                    None => return Err(SplitError::UnterminatedQuote),
                }
            },
            '\\' => {
                if let Some(n) = chars.next() {
                    word.push(n);
                }
            }
            c => word.push(c),
        }
        in_word = true;
    }
    if in_word {
        words.push(word);
    }
    Ok(words)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(line: &str) -> Vec<String> {
        split(line).unwrap()
    }

    #[test]
    fn blanks_separate_words() {
        assert_eq!(s("  a \t b  "), ["a", "b"]);
        assert!(s("").is_empty() && s("   ").is_empty());
    }

    #[test]
    fn quotes_keep_blanks_and_join_neighbours() {
        assert_eq!(s("a 'b  c' \"d e\""), ["a", "b  c", "d e"]);
        assert_eq!(s("\"a\"'b'c"), ["abc"]);
        assert_eq!(s("'' \"\""), ["", ""]);
        assert_eq!(s("'a\\b'"), ["a\\b"]);
    }

    #[test]
    fn backslashes_follow_the_quote_they_are_in() {
        assert_eq!(s(r"f\ g \'h \\"), ["f g", "'h", "\\"]);
        assert_eq!(s(r#""a\"b\\c\$d\`e\nf""#), ["a\"b\\c$d`e\\nf"]);
        assert_eq!(s("a\\"), ["a"]);
        assert_eq!(s("\\"), [""]);
    }

    #[test]
    fn unterminated_quotes_and_long_lines_are_errors() {
        for bad in ["a 'b", "\"b", "\"b\\", "'"] {
            assert_eq!(split(bad), Err(SplitError::UnterminatedQuote), "{bad}");
        }
        assert!(split(&"a".repeat(MAX_LINE)).is_ok());
        assert_eq!(split(&"a".repeat(MAX_LINE + 1)), Err(SplitError::TooLong));
    }

    #[test]
    fn a_nul_byte_is_refused_before_exec_would_refuse_it() {
        assert_eq!(split("a\0b"), Err(SplitError::Nul));
        assert_eq!(split("'\0'"), Err(SplitError::Nul));
    }
}
