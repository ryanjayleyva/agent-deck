//! Runs `lib/login-path.sh` from the shell checkout and `login_path` with the same stub
//! SHELL and PATH, and compares the PATH each reports. Skipped unless `AGENT_DECK_SHELL_DIR`
//! points at a checkout of the `shell-final` tag. The time limit and output cap are new in
//! Rust and have no shell counterpart; they are tested in the module.

mod common;

use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

use agent_deck::env::Env;
use agent_deck::login_path::login_path;

fn stub(dir: &Path, name: &str, body: &str) -> String {
    let p = dir.join(name);
    std::fs::write(&p, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    p.display().to_string()
}

fn marker(path: &str) -> String {
    format!("printf '\\n__REX_PATH__%s__REX_END__\\n' '{path}'")
}

/// What the script prints, as a PATH; `None` when it prints nothing.
fn shell_says(script: &Path, shell: &str, path: &str) -> Option<OsString> {
    let out = Command::new("sh")
        .arg(script)
        .env_clear()
        .env("HOME", "/nonexistent")
        .env("SHELL", shell)
        .env("PATH", path)
        .output()
        .unwrap();
    assert!(out.status.success());
    let mut line = out.stdout;
    if line.last() == Some(&b'\n') {
        line.pop();
    }
    (!line.is_empty()).then(|| OsString::from_vec(line))
}

#[test]
fn same_path_as_the_shell_script() {
    let Some(root) = common::shell_dir() else {
        return;
    };
    let script = root.join("lib/login-path.sh");
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    let plain = d.join("plain");
    std::fs::write(&plain, "#!/bin/sh\n").unwrap();
    // A bash stub that reports its -c argument, to compare what each side asks for.
    let bash_dir = d.join("b");
    std::fs::create_dir(&bash_dir).unwrap();
    let echo_arg = "printf '\\n__REX_PATH__%s__REX_END__\\n' \"$2\"";
    let cases = [
        ("marker", stub(d, "a", &marker("/a:/b"))),
        (
            "noise",
            stub(
                d,
                "b1",
                &format!("echo noise\n{}\necho after", marker("/n")),
            ),
        ),
        (
            "two markers",
            stub(d, "c", &format!("{}\n{}", marker("/1"), marker("/2"))),
        ),
        (
            "empty then earlier",
            stub(d, "c2", &format!("{}\n{}", marker("/1"), marker(""))),
        ),
        ("empty", stub(d, "e", &marker(""))),
        ("no marker", stub(d, "n", "echo hi")),
        ("exit 1", stub(d, "f", "exit 1")),
        (
            "marker then exit 1",
            stub(d, "g", &format!("{}\nexit 1", marker("/g"))),
        ),
        ("bash name", stub(&bash_dir, "bash", echo_arg)),
        ("other name", stub(d, "other", echo_arg)),
        ("relative", "sh".to_string()),
        ("non-executable", plain.display().to_string()),
        ("missing", "/no/such/shell".to_string()),
    ];
    for (name, shell) in cases {
        // No zsh on this PATH, so an ignored SHELL means nothing on both sides.
        let path = "/usr/bin:/bin";
        let want = shell_says(&script, &shell, path);
        let env = Env::from_pairs([("SHELL", shell.as_str()), ("PATH", path)]);
        // The stub zsh fallback is covered in the module; here the system may have a real one.
        if want.is_none() || !["relative", "non-executable", "missing"].contains(&name) {
            assert_eq!(login_path(&env), want, "{name}");
        }
    }
}
