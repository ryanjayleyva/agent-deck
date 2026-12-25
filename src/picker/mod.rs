//! The agent picker. The model (agents, installed or not, filter, rows, selection) and
//! the frame drawing take no terminal; only `app` runs the screen and launches agents.

mod app;
mod config;
mod layout;
mod menu;
mod model;
mod render;
mod state;

pub use app::run;
pub use config::{AgentDef, Config, EMBEDDED_CONFIG, installed_binary, load_config, parse};
pub use model::{Agent, Picker, Row};
pub use state::{read_last, remember, state_file};
