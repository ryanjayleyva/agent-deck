//! The agent picker. The model (agents, installed or not, filter, rows, selection) and
//! the frame drawing take no terminal; only `app` runs the screen and launches agents.

mod app;
mod config;
mod layout;
mod model;
mod render;
mod state;

pub(crate) use app::{PICK_USAGE, run};
pub(crate) use config::installed_binary;
#[cfg(test)]
pub(crate) use config::{AgentDef, EMBEDDED_CONFIG, parse};
pub(crate) use model::{Picker, Row};
#[cfg(test)]
pub(crate) use state::state_file;
pub(crate) use state::{read_last, remember};
