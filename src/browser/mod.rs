//! The session browser. The model (which rows are listed, how they scroll) and the
//! frame drawing take no terminal; only `app` runs the screen.

mod app;
mod layout;
mod model;
mod order;
mod preview;
mod render;
mod select;
mod view;
mod window;

pub use app::run;
pub use layout::{Layout, plan_layout};
pub use model::{Browser, BrowserSession, Project, project_folder_for};
pub use window::{Window, plan_window};

use crate::handoff::Agent;

/// One row of the list, top to bottom. The numbers index `Browser::projects`
/// and `Browser::sessions`; only a `Session` can be selected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entry {
    /// The heading of an agent's section.
    Section(Agent),
    /// The heading of a project.
    Project(usize),
    /// A session.
    Session(usize),
}
