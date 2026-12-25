//! How the screen is shared out, and which rows of the list are drawn.

use super::Row;

/// The terminal size from which the logo fits.
const LOGO_ROWS: usize = 18;
const LOGO_COLUMNS: usize = 14;
/// Lines the screen uses besides the banner and the list.
const RESERVED_LINES: usize = 10;

/// The banner above the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Banner {
    /// Three claw slashes, three rows tall.
    Logo,
    /// A single line with the name.
    Title,
}

/// What the layout does with the terminal's size.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Layout {
    pub banner: Banner,
    /// Lines the banner takes.
    pub header_rows: usize,
    /// Rows the list gets, headings included.
    pub visible_rows: usize,
    /// Width between the corners of the box.
    pub box_inner: usize,
}

/// Share the screen out for a terminal of `rows` by `columns` and a list of `view_len` rows.
/// `menu_rows` are the lines the install menu takes beyond the three it replaces.
pub fn plan_layout(rows: usize, columns: usize, view_len: usize, menu_rows: usize) -> Layout {
    let (banner, header_rows) = if rows >= LOGO_ROWS && columns >= LOGO_COLUMNS {
        (Banner::Logo, 3)
    } else {
        (Banner::Title, 1)
    };
    let visible_rows = rows
        .saturating_sub(RESERVED_LINES + header_rows + menu_rows)
        .max(3)
        .min(view_len);
    Layout {
        banner,
        header_rows,
        visible_rows,
        box_inner: columns.saturating_sub(2).max(10),
    }
}

/// Which rows of the view are drawn, as positions starting at 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Window {
    pub first_visible: usize,
    pub last_visible: usize,
    /// Agents scrolled out of sight above and below.
    pub above: usize,
    pub below: usize,
}

/// Scroll so that agent `selected` is drawn with the heading right above it.
/// `first_visible` is where the window was before.
pub fn plan_window(
    view: &[Row],
    selected: Option<usize>,
    first_visible: usize,
    visible_rows: usize,
) -> Window {
    let is_agent = |row: &Row| matches!(row, Row::Agent(_));
    // No selection, or one not in the view, counts as the first row.
    let pos = selected
        .and_then(|s| view.iter().position(|r| *r == Row::Agent(s)))
        .unwrap_or(0);

    // Keep the heading right above the selected agent in view.
    let top = if pos > 0 && !view.get(pos - 1).is_some_and(is_agent) {
        pos - 1
    } else {
        pos
    };

    let mut first = first_visible.min(top);
    if pos >= first.saturating_add(visible_rows) {
        first = (pos + 1).saturating_sub(visible_rows);
    }
    // A shorter list must not leave blank rows at the end.
    if first.saturating_add(visible_rows) > view.len() {
        first = view.len().saturating_sub(visible_rows);
    }
    let end = (first + visible_rows).min(view.len());

    Window {
        first_visible: first,
        last_visible: end.saturating_sub(1),
        above: view.iter().take(first).filter(|r| is_agent(r)).count(),
        below: view.iter().skip(end).filter(|r| is_agent(r)).count(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use Row::{Agent as A, Installed as I, Missing as M};

    fn flat(n: usize) -> Vec<Row> {
        (0..n).map(A).collect()
    }

    fn layout(rows: usize, columns: usize) -> (Banner, usize, usize, usize) {
        let l = plan_layout(rows, columns, 100, 0);
        (l.banner, l.header_rows, l.visible_rows, l.box_inner)
    }

    #[test]
    fn sizes() {
        assert_eq!(layout(80, 24), (Banner::Logo, 3, 67, 22));
        assert_eq!(layout(24, 80), (Banner::Logo, 3, 11, 78));
        assert_eq!(layout(12, 40), (Banner::Title, 1, 3, 38));
        assert_eq!(layout(8, 20), (Banner::Title, 1, 3, 18));
        assert_eq!(layout(18, 14), (Banner::Logo, 3, 5, 12));
        assert_eq!(layout(17, 14), (Banner::Title, 1, 6, 12));
        assert_eq!(layout(18, 13), (Banner::Title, 1, 7, 11));
        assert_eq!(layout(18, 4), (Banner::Title, 1, 7, 10));
        assert_eq!(layout(0, 0).2, 3);
    }

    #[test]
    fn visible_rows_cap_at_view_length() {
        assert_eq!(plan_layout(24, 80, 5, 0).visible_rows, 5);
        assert_eq!(plan_layout(24, 80, 0, 0).visible_rows, 0);
    }

    #[test]
    fn scrolls_down_and_up() {
        let v = flat(10);
        let w = plan_window(&v, Some(5), 0, 3);
        assert_eq!(
            (w.first_visible, w.last_visible, w.above, w.below),
            (3, 5, 3, 4)
        );
        let w = plan_window(&v, Some(1), 3, 3);
        assert_eq!(
            (w.first_visible, w.last_visible, w.above, w.below),
            (1, 3, 1, 6)
        );
    }

    #[test]
    fn heading_stays_above_selection() {
        let v = vec![I, A(0), A(1), M, A(2), A(3)];
        let w = plan_window(&v, Some(2), 3, 3);
        assert_eq!(
            (w.first_visible, w.last_visible, w.above, w.below),
            (3, 5, 2, 0)
        );
        let w = plan_window(&v, Some(0), 3, 3);
        assert_eq!((w.first_visible, w.above, w.below), (0, 0, 2));
    }

    #[test]
    fn shrinking_view_leaves_no_blank_rows() {
        let w = plan_window(&flat(4), Some(3), 8, 3);
        assert_eq!((w.first_visible, w.last_visible), (1, 3));
    }

    #[test]
    fn no_selection_scrolls_to_top() {
        let w = plan_window(&flat(10), None, 2, 3);
        assert_eq!((w.first_visible, w.above, w.below), (0, 0, 7));
    }

    #[test]
    fn tiny_and_empty() {
        let w = plan_window(&flat(5), Some(2), 0, 1);
        assert_eq!(
            (w.first_visible, w.last_visible, w.above, w.below),
            (2, 2, 2, 2)
        );
        let w = plan_window(&flat(5), Some(2), 0, 0);
        assert_eq!((w.above, w.below), (3, 2));
        let w = plan_window(&[], None, 0, 0);
        assert_eq!(
            (w.first_visible, w.last_visible, w.above, w.below),
            (0, 0, 0, 0)
        );
    }
}
