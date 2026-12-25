//! The rows on screen.

use super::{Browser, Entry};

impl Browser {
    /// Fill `view` from `project_order`: a heading for each agent when there are
    /// several, then a heading for each of its projects, then their sessions.
    pub fn build_view(&mut self) {
        self.view.clear();
        let multi = self.agents.len() > 1;
        let mut section = None;
        for &index in &self.project_order {
            let Some(project) = self.projects.get(index) else {
                continue;
            };
            if multi && section != Some(project.agent) {
                section = Some(project.agent);
                self.view.push(Entry::Section(project.agent));
            }
            self.view.push(Entry::Project(index));
            for (session, s) in self.sessions.iter().enumerate() {
                if s.project == index {
                    self.view.push(Entry::Session(session));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::handoff::AgentKind;

    fn built(agents: Vec<AgentKind>) -> Browser {
        let mut b = Browser::new(agents);
        b.add_session(AgentKind::Claude, "a", "r", "i", 3);
        b.add_session(AgentKind::Pi, "p", "r", "i", 2);
        b.add_session(AgentKind::Claude, "b", "r", "i", 1);
        b.add_session(AgentKind::Claude, "a", "r", "i", 0);
        b.order_projects(|_| "b".to_string());
        b.build_view();
        b
    }

    #[test]
    fn one_agent_has_no_section_headings() {
        let b = built(vec![AgentKind::Claude]);
        assert_eq!(
            b.view,
            [
                Entry::Project(2),
                Entry::Session(2),
                Entry::Project(0),
                Entry::Session(0),
                Entry::Session(3),
            ]
        );
    }

    #[test]
    fn several_agents_have_section_headings() {
        let b = built(vec![AgentKind::Claude, AgentKind::Pi]);
        assert_eq!(
            b.view,
            [
                Entry::Section(AgentKind::Claude),
                Entry::Project(2),
                Entry::Session(2),
                Entry::Project(0),
                Entry::Session(0),
                Entry::Session(3),
                Entry::Section(AgentKind::Pi),
                Entry::Project(1),
                Entry::Session(1),
            ]
        );
    }

    #[test]
    fn nothing_listed_gives_an_empty_view() {
        let mut b = Browser::new(vec![AgentKind::Claude, AgentKind::Pi]);
        b.build_view();
        assert!(b.view.is_empty());
    }
}
