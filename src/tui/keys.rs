//! Reading one key from a stream of bytes.

use std::io;

/// One key press.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Key {
    /// A character, including space, enter (`\n` or `\r`) and control characters.
    Char(char),
    /// The up arrow.
    Up,
    /// The down arrow.
    Down,
    /// A lone escape, with nothing after it.
    Escape,
    /// Any other escape sequence.
    Unknown,
    /// The window changed size. Nothing was typed.
    Resize,
}

/// Where the bytes come from.
pub trait ByteSource {
    /// The next byte. With `timeout` false it waits for one. With `timeout`
    /// true it waits only a short moment and gives `None`
    /// when nothing came. `None` without a timeout is the end of the input.
    fn read_byte(&mut self, timeout: bool) -> io::Result<Option<u8>>;

    /// Hand one byte back: the next `read_byte` gives it again.
    fn push_back(&mut self, byte: u8);

    /// Whether the window was resized since the last call. A waiting `read_byte`
    /// gives `None` for that, and [`read_key`] turns the `None` into [`Key::Resize`].
    fn resized(&mut self) -> bool {
        false
    }
}

/// Read one key. `None` is the end of the input (or a signal).
pub fn read_key(source: &mut impl ByteSource) -> io::Result<Option<Key>> {
    let Some(first) = next_char(source, false)? else {
        return Ok(source.resized().then_some(Key::Resize));
    };
    if first != '\x1b' {
        return Ok(Some(Key::Char(first)));
    }
    // Like the shell: the sequence is "[" up to a letter or "~", or "O" and one more character.
    let Some(next) = next_char(source, true)? else {
        return Ok(Some(Key::Escape));
    };
    let mut sequence = String::from(next);
    match next {
        '[' => {
            while let Some(c) = next_char(source, true)? {
                sequence.push(c);
                if c.is_ascii_alphabetic() || c == '~' {
                    break;
                }
            }
        }
        'O' => sequence.extend(next_char(source, true)?),
        _ => {}
    }
    Ok(Some(match sequence.as_str() {
        "[A" | "OA" => Key::Up,
        "[B" | "OB" => Key::Down,
        _ => Key::Unknown,
    }))
}

/// The next character. Only the first byte waits as `timeout` says.
fn next_char(source: &mut impl ByteSource, timeout: bool) -> io::Result<Option<char>> {
    let Some(first) = source.read_byte(timeout)? else {
        return Ok(None);
    };
    Ok(Some(decode_char(source, first)?))
}

/// Decode the character starting with `first`; invalid input is U+FFFD. The shell's
/// `read -k1` swallows the byte after a cut-short character; here that byte is
/// handed back and becomes the next key.
fn decode_char(source: &mut impl ByteSource, first: u8) -> io::Result<char> {
    let length = match first {
        0xc2..=0xdf => 2,
        0xe0..=0xef => 3,
        0xf0..=0xf4 => 4,
        _ => 1,
    };
    let mut bytes = vec![first];
    while bytes.len() < length {
        // A terminal sends a whole character at once, so a gap means it was cut short.
        match source.read_byte(true)? {
            Some(byte @ 0x80..=0xbf) => bytes.push(byte),
            Some(byte) => {
                source.push_back(byte);
                break;
            }
            None => break,
        }
    }
    Ok(std::str::from_utf8(&bytes)
        .ok()
        .and_then(|text| text.chars().next())
        .unwrap_or('\u{fffd}'))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Bytes to serve; `None` is a timeout, and the end of the list is the end of the input.
    struct Fake<'a>(
        std::iter::Copied<std::slice::Iter<'a, Option<u8>>>,
        Option<u8>,
    );

    impl ByteSource for Fake<'_> {
        fn read_byte(&mut self, _timeout: bool) -> io::Result<Option<u8>> {
            Ok(self.1.take().or_else(|| self.0.next().flatten()))
        }

        fn push_back(&mut self, byte: u8) {
            self.1 = Some(byte);
        }
    }

    fn keys(items: &[Option<u8>]) -> Vec<Key> {
        let mut source = Fake(items.iter().copied(), None);
        let mut out = Vec::new();
        while let Some(key) = read_key(&mut source).unwrap() {
            out.push(key);
            if out.len() > 20 {
                break;
            }
        }
        out
    }

    fn bytes(text: &[u8]) -> Vec<Option<u8>> {
        text.iter().map(|&b| Some(b)).collect()
    }

    fn one(text: &[u8]) -> Vec<Key> {
        keys(&bytes(text))
    }

    #[test]
    fn plain_keys() {
        assert_eq!(one(b"a"), [Key::Char('a')]);
        assert_eq!(one(b" "), [Key::Char(' ')]);
        assert_eq!(one(b"\n"), [Key::Char('\n')]);
        assert_eq!(one(b"\r"), [Key::Char('\r')]);
        assert_eq!(one(b"\x03"), [Key::Char('\u{3}')]);
        assert_eq!(one(b"ab"), [Key::Char('a'), Key::Char('b')]);
        assert_eq!(one(b""), []);
    }

    #[test]
    fn arrows() {
        assert_eq!(one(b"\x1b[A"), [Key::Up]);
        assert_eq!(one(b"\x1bOA"), [Key::Up]);
        assert_eq!(one(b"\x1b[B"), [Key::Down]);
        assert_eq!(one(b"\x1bOB"), [Key::Down]);
        assert_eq!(one(b"\x1b[A\x1b[Bq"), [Key::Up, Key::Down, Key::Char('q')]);
    }

    #[test]
    fn other_sequences_are_consumed() {
        assert_eq!(one(b"\x1b[C"), [Key::Unknown]);
        assert_eq!(one(b"\x1b[3~x"), [Key::Unknown, Key::Char('x')]);
        assert_eq!(one(b"\x1b[1;5Ax"), [Key::Unknown, Key::Char('x')]);
        assert_eq!(one(b"\x1bOPx"), [Key::Unknown, Key::Char('x')]);
        // Shell quirk: after ESC and another byte only that byte is taken.
        assert_eq!(one(b"\x1bxy"), [Key::Unknown, Key::Char('y')]);
        // A character is not split, whatever its length.
        assert_eq!(one("\x1bé".as_bytes()), [Key::Unknown]);
        assert_eq!(one("\x1bOé".as_bytes()), [Key::Unknown]);
    }

    #[test]
    fn escape_and_partial_sequences() {
        assert_eq!(one(b"\x1b"), [Key::Escape]);
        let mut input = bytes(b"\x1b");
        input.push(None);
        input.extend(bytes(b"a"));
        assert_eq!(keys(&input), [Key::Escape, Key::Char('a')]);
        // A timeout in the middle ends the sequence.
        let mut input = bytes(b"\x1b[1");
        input.push(None);
        input.extend(bytes(b"a"));
        assert_eq!(keys(&input), [Key::Unknown, Key::Char('a')]);
        assert_eq!(one(b"\x1b["), [Key::Unknown]);
        assert_eq!(one(b"\x1bO"), [Key::Unknown]);
    }

    #[test]
    fn multibyte_characters() {
        assert_eq!(one("é".as_bytes()), [Key::Char('é')]);
        assert_eq!(one("€".as_bytes()), [Key::Char('€')]);
        assert_eq!(one("🦀x".as_bytes()), [Key::Char('🦀'), Key::Char('x')]);
    }

    #[test]
    fn a_resize_is_a_key_once() {
        struct Resizing(bool);
        impl ByteSource for Resizing {
            fn read_byte(&mut self, _timeout: bool) -> io::Result<Option<u8>> {
                Ok(None)
            }
            fn push_back(&mut self, _byte: u8) {}
            fn resized(&mut self) -> bool {
                std::mem::take(&mut self.0)
            }
        }
        let mut source = Resizing(true);
        assert_eq!(read_key(&mut source).unwrap(), Some(Key::Resize));
        assert_eq!(read_key(&mut source).unwrap(), None);
    }

    #[test]
    fn invalid_utf8() {
        for lead in [0x80, 0xbf, 0xc0, 0xc1, 0xf5, 0xff] {
            assert_eq!(one(&[lead]), [Key::Char('\u{fffd}')]);
            assert_eq!(one(&[lead, b'a']), [Key::Char('\u{fffd}'), Key::Char('a')]);
        }
    }

    #[test]
    fn a_cut_short_character_does_not_swallow_the_next_key() {
        let broken: [&[u8]; 6] = [
            &[0xc3, b'a'],
            &[0xe2, 0x82, b'a'],
            &[0xf0, 0x9f, 0xa6, b'a'],
            &[0xe0, 0x80, b'a'],
            &[0xed, 0xa0, 0x80, b'a'],
            &[0xf4, 0x90, 0x80, 0x80, b'a'],
        ];
        for bytes in broken {
            assert_eq!(
                one(bytes),
                [Key::Char('\u{fffd}'), Key::Char('a')],
                "{bytes:x?}"
            );
        }
    }

    #[test]
    fn a_cut_short_character_ends_at_a_pause() {
        let mut input = bytes(&[0xe2, 0x82]);
        input.push(None);
        input.extend(bytes(b"a"));
        assert_eq!(keys(&input), [Key::Char('\u{fffd}'), Key::Char('a')]);
    }

    #[test]
    fn the_byte_after_a_cut_short_character_starts_the_next_key() {
        assert_eq!(one(b"\xe2\x1b[A"), [Key::Char('\u{fffd}'), Key::Up]);
        assert_eq!(one(b"\xe2\x1b"), [Key::Char('\u{fffd}'), Key::Escape]);
        assert_eq!(
            one(b"\xc3\xe2\x82\xac"),
            [Key::Char('\u{fffd}'), Key::Char('\u{20ac}')]
        );
    }
}
