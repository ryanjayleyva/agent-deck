//! Compares `agent_deck::install::options` with `bin/install.sh <binary> --options` under
//! controlled PATHs: stub `brew` present or not, for each agent and an unknown one. Skipped
//! unless `AGENT_DECK_SHELL_DIR` points at a checkout of the shell launcher.

mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::process::Command;

use agent_deck::Env;
use agent_deck::install::{Way, options};

#[test]
fn options_match_the_shell() {
    let Some(shell) = common::shell_dir() else {
        return;
    };
    let script = shell.join("bin/install.sh");
    let tmp = tempfile::tempdir().unwrap();
    let stubs = tmp.path().canonicalize().unwrap();
    for name in ["brew", "curl"] {
        let p = stubs.join(name);
        fs::write(&p, "#!/bin/sh\n").unwrap();
        fs::set_permissions(&p, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let empty = stubs.join("empty");
    fs::create_dir(&empty).unwrap();

    // The shell scripts need uname, dirname and sed, so they get /usr/bin:/bin after the
    // stub folder; neither has brew.
    for (dir, has_brew) in [(&stubs, true), (&empty, false)] {
        for binary in ["claude", "opencode", "pi", "nope"] {
            let out = Command::new("/bin/bash")
                .arg(&script)
                .args([binary, "--options"])
                .env("PATH", format!("{}:/usr/bin:/bin", dir.display()))
                .output()
                .unwrap();
            let env = Env::from_pairs([("PATH", format!("{}:/usr/bin:/bin", dir.display()))]);
            let got = options(binary, &env);
            match got {
                Ok(methods) => {
                    let text: String = methods
                        .iter()
                        .map(|m| format!("{}|{}\n", way_name(m.way), m.command))
                        .collect();
                    assert_eq!(out.status.code(), Some(0), "{binary} brew={has_brew}");
                    assert_eq!(
                        text,
                        String::from_utf8_lossy(&out.stdout),
                        "{binary} brew={has_brew}"
                    );
                }
                Err(e) => {
                    assert_eq!(out.status.code(), Some(1), "{binary}");
                    assert_eq!(format!("{e}\n"), String::from_utf8_lossy(&out.stderr));
                }
            }
        }
    }
}

fn way_name(way: Way) -> &'static str {
    match way {
        Way::Brew => "brew",
        Way::Curl => "curl",
        Way::Docs => "docs",
    }
}
