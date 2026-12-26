//! Moving the selection over the sessions.

use super::{Browser, Entry};

fn listed(view: &[Entry]) -> impl DoubleEndedIterator<Item = usize> + '_ {
    view.iter().filter_map(|entry| match entry {
        Entry::Session(session) => Some(*session),
        _ => None,
    })
}

impl Browser {
    /// Select the first session in the view, or nothing.
    pub fn select_first_listed(&mut self) {
        let first = listed(&self.view).next();
        self.selected = first;
    }

    /// Select the last session in the view.
    pub fn select_last_listed(&mut self) {
        if let Some(last) = listed(&self.view).next_back() {
            self.selected = Some(last);
        }
    }

    /// Move the selection by `step` (1 or -1) over the headings to the next session.
    pub fn move_selection(&mut self, step: i32) {
        let Some(selected) = self.selected else {
            return;
        };
        let Some(at) = self
            .view
            .iter()
            .position(|e| *e == Entry::Session(selected))
        else {
            return;
        };
        let next = if step < 0 {
            self.view.get(..at).and_then(|before| {
                before.iter().rev().find_map(|e| match e {
                    Entry::Session(s) => Some(*s),
                    _ => None,
                })
            })
        } else {
            self.view.get(at + 1..).and_then(|after| {
                after.iter().find_map(|e| match e {
                    Entry::Session(s) => Some(*s),
                    _ => None,
                })
            })
        };
        if next.is_some() {
            self.selected = next;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::handoff::AgentKind;

    fn browser() -> Browser {
        let mut b = Browser::new(vec![AgentKind::Claude, AgentKind::Pi]);
        b.add_session(AgentKind::Claude, "a", "r", "i", 2);
        b.add_session(AgentKind::Pi, "p", "r", "i", 1);
        b.add_session(AgentKind::Pi, "p", "r", "i", 0);
        b.order_projects(|_| String::new());
        b.build_view();
        b
    }

    #[test]
    fn moves_over_headings_and_stops_at_both_ends() {
        let mut b = browser();
        b.select_first_listed();
        assert_eq!(b.selected, Some(0));
        b.move_selection(-1);
        assert_eq!(b.selected, Some(0));
        b.move_selection(1);
        assert_eq!(b.selected, Some(1));
        b.move_selection(1);
        assert_eq!(b.selected, Some(2));
        b.move_selection(1);
        assert_eq!(b.selected, Some(2));
        b.move_selection(-1);
        b.move_selection(-1);
        assert_eq!(b.selected, Some(0));
    }

    #[test]
    fn selects_the_last_listed() {
        let mut b = browser();
        b.select_last_listed();
        assert_eq!(b.selected, Some(2));
    }

    #[test]
    fn nothing_to_select_without_sessions() {
        let mut b = Browser::new(vec![AgentKind::Claude]);
        b.build_view();
        b.select_first_listed();
        assert_eq!(b.selected, None);
        b.select_last_listed();
        b.move_selection(1);
        b.move_selection(-1);
        assert_eq!(b.selected, None);
    }
}
