//! Tests that run the same input through the frozen shell launcher and through this crate and
//! compare the results (the "oracle"). They live inside the crate so they can reach internals
//! that are not public. `shell_dir` says where the shell checkout is and makes CI fail when it
//! is missing; see `tests/common/mod.rs`, which is shared with the integration tests.

#[path = "../../tests/common/mod.rs"]
mod common;

mod boxdraw;
mod browser_layout;
mod browser_model;
mod browser_window;
mod handoff;
mod keys;
mod login_path;
mod naming;
mod picker_config;
mod picker_model;
mod picker_state;
mod readers;
mod text;
mod words;
