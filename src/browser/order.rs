//! Which project of each section is listed first.

use super::Browser;
use crate::handoff::AgentKind;

impl Browser {
    /// Fill `project_order`: sections in agent order, and in each the project for
    /// the folder `current(agent)`, then the rest in the order they were found.
    pub fn order_projects(&mut self, current: impl Fn(AgentKind) -> String) {
        self.project_order.clear();
        for &agent in &self.agents {
            let first = self
                .project_for_folder
                .get(&(agent as u8, current(agent)))
                .copied();
            self.project_order.extend(first);
            for (index, project) in self.projects.iter().enumerate() {
                if project.agent == agent && Some(index) != first {
                    self.project_order.push(index);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn browser() -> Browser {
        let mut b = Browser::new(vec![AgentKind::Claude, AgentKind::Pi]);
        b.add_session(AgentKind::Pi, "p0", "r", "i", 3);
        b.add_session(AgentKind::Claude, "c0", "r", "i", 2);
        b.add_session(AgentKind::Claude, "c1", "r", "i", 1);
        b.add_session(AgentKind::Pi, "p1", "r", "i", 0);
        b
    }

    #[test]
    fn current_project_goes_first_in_each_section() {
        let mut b = browser();
        b.order_projects(|agent| match agent {
            AgentKind::Claude => "c1".to_string(),
            _ => "p1".to_string(),
        });
        assert_eq!(b.project_order, [2, 1, 3, 0]);
    }

    #[test]
    fn unknown_current_keeps_found_order_and_skips_other_agents() {
        let mut b = browser();
        b.agents = vec![AgentKind::Pi];
        b.order_projects(|_| "nope".to_string());
        assert_eq!(b.project_order, [0, 3]);
    }

    #[test]
    fn no_projects_gives_empty_order() {
        let mut b = Browser::new(vec![AgentKind::Claude]);
        b.order_projects(|_| String::new());
        assert!(b.project_order.is_empty());
    }
}
