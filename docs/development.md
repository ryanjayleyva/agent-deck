# Development

```sh
cargo build
cargo clippy --all-targets -- -D warnings
cargo test
```

Many tests compare agent-deck byte for byte with the earlier shell version of
the launcher, which is frozen at the `shell-final` tag. They need a checkout of
that tag and `zsh`, `jq` and `sqlite3`:

```sh
git worktree add ../agent-deck-shell shell-final
AGENT_DECK_SHELL_DIR=../agent-deck-shell cargo test
```

Without `AGENT_DECK_SHELL_DIR` those tests are skipped. CI runs them, along
with `cargo fmt --check`, `cargo audit` and `cargo deny` (see
[.github/workflows/test.yml](../.github/workflows/test.yml)).

`.githooks/pre-commit` loads both terminal modules and needs `rex` installed.
Enable it with `git config core.hooksPath .githooks`.
