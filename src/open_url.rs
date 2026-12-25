//! Open a web page in the default browser (macOS `open`).

use std::process::{Command, Stdio};

/// True for an `http://` or `https://` URL with nothing after the scheme that is whitespace or a
/// control character. Keeps a bad config line from making `open` launch a file or an app.
fn is_safe_url(url: &str) -> bool {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"));
    rest.is_some_and(|r| !r.is_empty()) && !url.chars().any(|c| c.is_control() || c.is_whitespace())
}

/// Open `url` with `/usr/bin/open`. False when the URL is not safe or `open` fails.
pub fn open_url(url: &str) -> bool {
    is_safe_url(url)
        && Command::new("/usr/bin/open")
            .arg("--")
            .arg(url)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_http_and_https() {
        assert!(is_safe_url("https://example.com/a?b=c#d"));
        assert!(is_safe_url("http://localhost:3000"));
    }

    #[test]
    fn rejects_everything_else() {
        for bad in [
            "",
            "https://",
            "file:///etc/passwd",
            "-a Calc",
            "-a",
            "-https://x.com",
            " https://x.com",
            "https://x.com\n",
            "https://x.com/a b",
            "https://x.com/\u{7}",
            "https://x.com\t",
            "ftp://x.com",
            "HTTPS://x.com",
            "/Applications/Calculator.app",
        ] {
            assert!(!is_safe_url(bad), "{bad:?}");
        }
    }

    #[test]
    fn open_url_refuses_unsafe_without_running_open() {
        assert!(!open_url("file:///etc/passwd"));
    }
}
