//! The agent picker. The model (agents, installed or not, filter, rows, selection) and
//! the frame drawing take no terminal; only `app` runs the screen and launches agents.

mod app;
mod config;
mod layout;
mod model;
mod render;
mod state;

pub(crate) use app::run;
pub use config::{AgentDef, EMBEDDED_CONFIG, installed_binary, parse};
pub use model::{Picker, Row};
pub use state::{read_last, remember, state_file};
