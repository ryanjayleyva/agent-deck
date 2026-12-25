//! Scrolling the list so the selected session stays in view.

use super::Entry;

/// Which rows of the view are drawn, as positions in the view starting at 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Window {
    /// Position of the first drawn row.
    pub first_visible: usize,
    /// Position of the last drawn row.
    pub last_visible: usize,
    /// Sessions scrolled out of sight above.
    pub above: usize,
    /// Sessions scrolled out of sight below.
    pub below: usize,
}

/// Scroll so that session `selected` is drawn with the headings right above it.
/// `first_visible` is where the window was before, and `visible_rows` how many
/// rows the list gets.
pub fn plan_window(
    view: &[Entry],
    selected: usize,
    first_visible: usize,
    visible_rows: usize,
) -> Window {
    let is_session = |e: &Entry| matches!(e, Entry::Session(_));
    let heading_at = |pos: usize| view.get(pos).is_some_and(|e| !is_session(e));
    let section_at = |pos: usize| matches!(view.get(pos), Some(Entry::Section(_)));

    // A session missing from the view clamps to the last row.
    let pos = view
        .iter()
        .position(|e| *e == Entry::Session(selected))
        .unwrap_or(view.len().saturating_sub(1));

    // Keep the project heading and the section heading above it in view.
    let mut top = pos;
    if top > 0 && heading_at(top - 1) {
        top -= 1;
    }
    if top > 0 && section_at(top - 1) {
        top -= 1;
    }

    let mut first = first_visible.min(top);
    if pos >= first.saturating_add(visible_rows) {
        first = (pos + 1).saturating_sub(visible_rows);
    }
    if first.saturating_add(visible_rows) > view.len() {
        first = view.len().saturating_sub(visible_rows);
    }

    // Don't end the list on a heading whose sessions are cut off.
    let mut end = first.saturating_add(visible_rows);
    while end > first + 1 && heading_at(end - 1) {
        end -= 1;
    }

    Window {
        first_visible: first,
        last_visible: end.saturating_sub(1),
        above: view.iter().take(first).filter(|e| is_session(e)).count(),
        below: view.iter().skip(end).filter(|e| is_session(e)).count(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::handoff::AgentKind;

    use Entry::{Project as P, Section as S, Session as N};

    fn flat(n: usize) -> Vec<Entry> {
        (0..n).map(N).collect()
    }

    #[test]
    fn scrolls_down_and_up() {
        let v = flat(10);
        let w = plan_window(&v, 5, 0, 3);
        assert_eq!((w.first_visible, w.last_visible), (3, 5));
        assert_eq!((w.above, w.below), (3, 4));
        let w = plan_window(&v, 1, 3, 3);
        assert_eq!((w.first_visible, w.last_visible), (1, 3));
        assert_eq!((w.above, w.below), (1, 6));
    }

    #[test]
    fn headings_stay_above_selection() {
        let v = [
            S(AgentKind::Claude),
            P(0),
            N(0),
            N(1),
            S(AgentKind::Pi),
            P(1),
            N(2),
        ];
        let w = plan_window(&v, 0, 3, 3);
        assert_eq!(w.first_visible, 0);
        let w = plan_window(&v, 1, 0, 2);
        assert_eq!(w.first_visible, 2);
        let w = plan_window(&v, 2, 5, 3);
        assert_eq!(w.first_visible, 4);
    }

    #[test]
    fn does_not_end_on_heading() {
        let v = [N(0), N(1), P(1), N(2), N(3)];
        let w = plan_window(&v, 0, 0, 3);
        assert_eq!(w.last_visible, 1);
        assert_eq!((w.above, w.below), (0, 2));
    }

    #[test]
    fn first_visible_clamps_when_view_shrinks() {
        let v = flat(4);
        let w = plan_window(&v, 3, 9, 3);
        assert_eq!((w.first_visible, w.last_visible), (1, 3));
        let w = plan_window(&v, 0, 9, 10);
        assert_eq!((w.first_visible, w.above, w.below), (0, 0, 0));
    }

    #[test]
    fn tiny_windows_and_empty_view() {
        let v = flat(3);
        let w = plan_window(&v, 1, 0, 1);
        assert_eq!((w.first_visible, w.last_visible), (1, 1));
        assert_eq!((w.above, w.below), (1, 1));
        let w = plan_window(&v, 1, 0, 0);
        assert_eq!((w.above, w.below), (2, 1));
        let w = plan_window(&[], 0, 0, 0);
        assert_eq!((w.first_visible, w.above, w.below), (0, 0, 0));
        let w = plan_window(&[], 0, 4, 5);
        assert_eq!((w.first_visible, w.above, w.below), (0, 0, 0));
    }

    #[test]
    fn missing_selection_does_not_panic() {
        let w = plan_window(&flat(3), 9, 0, 2);
        assert_eq!((w.first_visible, w.last_visible), (1, 2));
    }
}
