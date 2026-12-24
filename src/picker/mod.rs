//! The agent picker's model: the agent list, which agents are installed, the filter,
//! the rows and the selection. No terminal code lives here.

mod config;
mod model;
mod state;

pub use config::{AgentDef, Config, EMBEDDED_CONFIG, installed_binary, load_config, parse};
pub use model::{Agent, Picker, Row};
pub use state::{read_last, remember, state_file};
