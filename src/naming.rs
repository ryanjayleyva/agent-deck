//! How Claude Code and Pi turn a working directory into a project folder name.

/// Claude Code's project folder for `dir`: every character that is not an ASCII
/// letter or digit becomes one `-`.
pub fn claude_folder_name(dir: &str) -> String {
    dir.chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect()
}

/// Pi's project folder for `dir`: one leading `/` or `\` is dropped, every `/`, `\`
/// and `:` becomes `-`, and the result is wrapped in `--`.
pub fn pi_folder_name(dir: &str) -> String {
    let rest = dir.strip_prefix(['/', '\\']).unwrap_or(dir);
    let body: String = rest
        .chars()
        .map(|c| {
            if matches!(c, '/' | '\\' | ':') {
                '-'
            } else {
                c
            }
        })
        .collect();
    format!("--{body}--")
}

#[cfg(test)]
mod tests {
    use super::*;

    // Expected values were recorded by running the shell launcher (tag shell-final).
    const CLAUDE: &[(&str, &str)] = &[
        ("/Users/me/my.app", "-Users-me-my-app"),
        ("/Users/me/my app", "-Users-me-my-app"),
        ("/", "-"),
        ("", ""),
        ("/Users/me/", "-Users-me-"),
        ("/Users/me//double", "-Users-me--double"),
        ("/Users/me/r\u{e9}sum\u{e9}", "-Users-me-r-sum-"),
        ("/Users/me/日本語", "-Users-me----"),
        ("/Users/me/emoji\u{1F600}dir", "-Users-me-emoji-dir"),
        ("/Users/me/e\u{301}x", "-Users-me-e-x"),
        ("/Users/me/.hidden/dir", "-Users-me--hidden-dir"),
        (
            "/Users/me/with-dash_and_underscore",
            "-Users-me-with-dash-and-underscore",
        ),
        ("/Users/me/UPPER123", "-Users-me-UPPER123"),
        ("relative/path", "relative-path"),
        ("C:\\Users\\me\\proj", "C--Users-me-proj"),
        ("/Users/me/new\nline", "-Users-me-new-line"),
    ];

    const PI: &[(&str, &str)] = &[
        ("/Users/me/my.app", "--Users-me-my.app--"),
        ("/Users/me/my app", "--Users-me-my app--"),
        ("/", "----"),
        ("", "----"),
        ("/Users/me/", "--Users-me---"),
        ("/Users/me//double", "--Users-me--double--"),
        ("/Users/me/résumé", "--Users-me-résumé--"),
        (
            "/Users/me/emoji\u{1F600}dir",
            "--Users-me-emoji\u{1F600}dir--",
        ),
        ("relative/path", "--relative-path--"),
        ("C:\\Users\\me\\proj", "--C--Users-me-proj--"),
        ("\\\\server\\share\\x", "---server-share-x--"),
        ("/tmp/a:b", "--tmp-a-b--"),
        ("//lead", "---lead--"),
        (":x", "---x--"),
        ("noslash", "--noslash--"),
    ];

    #[test]
    fn claude_folder_name_matches_the_shell_launcher() {
        for (dir, want) in CLAUDE {
            assert_eq!(claude_folder_name(dir), *want, "input {dir:?}");
        }
    }

    #[test]
    fn pi_folder_name_matches_the_shell_launcher() {
        for (dir, want) in PI {
            assert_eq!(pi_folder_name(dir), *want, "input {dir:?}");
        }
    }
}
