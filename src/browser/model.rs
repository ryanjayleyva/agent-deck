//! The sessions of every agent, grouped into projects.

use std::collections::HashMap;

use super::Entry;
use crate::handoff::AgentKind;
use crate::naming::{claude_folder_name, pi_folder_name};

/// One session, as the browser knows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrowserSession {
    pub(crate) agent: AgentKind,
    /// The handle the agent's readers take to read it.
    pub(crate) reference: String,
    /// The id shown in the detail line.
    pub(crate) id: String,
    /// Index into `Browser::projects`.
    pub project: usize,
    /// When it was last used, in epoch seconds.
    pub(crate) time: u64,
}

/// A project: one folder of one agent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Project {
    pub agent: AgentKind,
    pub(crate) folder: String,
    /// Index into `Browser::sessions` of the first session added to it.
    pub newest_session: usize,
    pub session_count: usize,
}

/// Every session, project and row of the browser, and what is selected.
#[derive(Debug, Clone)]
pub struct Browser {
    /// The agents with a section, in the order the sections are listed.
    pub agents: Vec<AgentKind>,
    /// In the order they were added, newest first within a project.
    pub sessions: Vec<BrowserSession>,
    /// In the order their folders were first seen.
    pub projects: Vec<Project>,
    /// Indexes into `projects`, as listed: the current project of each section first.
    pub project_order: Vec<usize>,
    /// The rows on screen, top to bottom.
    pub view: Vec<Entry>,
    /// Index into `sessions`, `None` when there are none.
    pub selected: Option<usize>,
    /// Keyed by the agent's discriminant, as `AgentKind` is not `Hash`.
    pub(super) project_for_folder: HashMap<(u8, String), usize>,
}

/// The project folder of `agent` that the directory `dir` falls in.
pub fn project_folder_for(agent: AgentKind, dir: &str) -> String {
    match agent {
        AgentKind::Claude => claude_folder_name(dir),
        AgentKind::OpenCode => dir.to_string(),
        AgentKind::Pi => pi_folder_name(dir),
    }
}

impl Browser {
    /// An empty browser with a section for each of `agents`.
    pub fn new(agents: Vec<AgentKind>) -> Self {
        Self {
            agents,
            sessions: Vec::new(),
            projects: Vec::new(),
            project_order: Vec::new(),
            view: Vec::new(),
            selected: None,
            project_for_folder: HashMap::new(),
        }
    }

    /// Add a session of `agent` in the project `folder`, creating the project the
    /// first time it is seen. Sessions are added newest first.
    pub fn add_session(
        &mut self,
        agent: AgentKind,
        folder: &str,
        reference: &str,
        id: &str,
        time: u64,
    ) {
        let key = (agent as u8, folder.to_string());
        let project = match self.project_for_folder.get(&key) {
            Some(&project) => project,
            None => {
                let project = self.projects.len();
                self.projects.push(Project {
                    agent,
                    folder: folder.to_string(),
                    newest_session: self.sessions.len(),
                    session_count: 0,
                });
                self.project_for_folder.insert(key, project);
                project
            }
        };
        if let Some(p) = self.projects.get_mut(project) {
            p.session_count += 1;
        }
        self.sessions.push(BrowserSession {
            agent,
            reference: reference.to_string(),
            id: id.to_string(),
            project,
            time,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_follow_each_agents_rule() {
        assert_eq!(project_folder_for(AgentKind::Claude, "/a/b.c"), "-a-b-c");
        assert_eq!(project_folder_for(AgentKind::Pi, "/a/b"), "--a-b--");
        assert_eq!(project_folder_for(AgentKind::OpenCode, "/a/b.c"), "/a/b.c");
    }

    #[test]
    fn sessions_group_into_projects() {
        let mut b = Browser::new(vec![AgentKind::Claude, AgentKind::Pi]);
        assert_eq!(b.selected, None);
        b.add_session(AgentKind::Claude, "x", "r0", "i0", 9);
        b.add_session(AgentKind::Pi, "x", "r1", "i1", 8);
        b.add_session(AgentKind::Claude, "x", "r2", "i2", 7);
        b.add_session(AgentKind::Claude, "y", "r3", "i3", 6);
        assert_eq!(b.projects.len(), 3);
        assert_eq!(b.projects[0].newest_session, 0);
        assert_eq!(b.projects[0].session_count, 2);
        assert_eq!(b.projects[1].agent, AgentKind::Pi);
        assert_eq!(b.projects[1].newest_session, 1);
        assert_eq!(b.projects[2].newest_session, 3);
        let projects: Vec<usize> = b.sessions.iter().map(|s| s.project).collect();
        assert_eq!(projects, [0, 1, 0, 2]);
        assert_eq!(b.sessions[2].reference, "r2");
        assert_eq!(b.sessions[2].time, 7);
    }
}
