//! How the screen is shared out.

/// What the layout does with the terminal's size.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Layout {
    /// Width between the corners of the box.
    pub box_inner: usize,
    /// Whether the line under the title is drawn.
    pub show_subtitle: bool,
    /// Lines in the preview, 0 when it is not drawn.
    pub preview_rows: usize,
    /// The preview was asked for but does not fit.
    pub preview_hidden: bool,
    /// Rows the list gets, headings included.
    pub visible_rows: usize,
}

/// Lines the box, title, hints and counters take.
const RESERVED_LINES: usize = 8;
/// Fewest rows the list gets before the preview gives way.
const MIN_LIST_ROWS: usize = 3;
/// Fewest terminal rows that still show the subtitle.
const SUBTITLE_MIN_ROWS: usize = 14;
/// Below this many terminal rows the list may shrink to one row.
const TINY_ROWS: usize = 10;
/// Narrowest the box gets.
const MIN_BOX_INNER: usize = 10;
/// Fewest lines in the preview.
const PREVIEW_MIN_ROWS: usize = 3;
/// Lines the preview's border takes.
const PREVIEW_BORDER_ROWS: usize = 2;

/// Share the screen out for a terminal of `terminal_rows` by `terminal_columns`,
/// a list of `view_len` rows, and a preview that is `previewing` or not.
pub fn plan_layout(
    terminal_rows: usize,
    terminal_columns: usize,
    view_len: usize,
    previewing: bool,
) -> Layout {
    let box_inner = terminal_columns.saturating_sub(2).max(MIN_BOX_INNER);
    let show_subtitle = terminal_rows >= SUBTITLE_MIN_ROWS;
    let reserved = if show_subtitle {
        RESERVED_LINES
    } else {
        RESERVED_LINES - 1
    };

    let mut preview_rows = 0;
    let mut preview_hidden = false;
    if previewing {
        preview_rows = (terminal_rows / 3).max(PREVIEW_MIN_ROWS);
        let left = terminal_rows.saturating_sub(reserved + preview_rows + PREVIEW_BORDER_ROWS);
        if left < MIN_LIST_ROWS {
            preview_rows = 0;
            preview_hidden = true;
        }
    }
    let preview_block = if preview_rows > 0 {
        preview_rows + PREVIEW_BORDER_ROWS
    } else {
        0
    };

    let floor = if terminal_rows < TINY_ROWS {
        1
    } else {
        MIN_LIST_ROWS
    };
    let visible_rows = terminal_rows
        .saturating_sub(reserved + preview_block)
        .max(floor)
        .min(view_len);
    Layout {
        box_inner,
        show_subtitle,
        preview_rows,
        preview_hidden,
        visible_rows,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn l(r: usize, c: usize, n: usize, p: bool) -> (usize, bool, usize, bool, usize) {
        let x = plan_layout(r, c, n, p);
        (
            x.box_inner,
            x.show_subtitle,
            x.preview_rows,
            x.preview_hidden,
            x.visible_rows,
        )
    }

    #[test]
    fn sizes() {
        // (box_inner, subtitle, preview_rows, hidden, visible)
        assert_eq!(l(24, 80, 100, false), (78, true, 0, false, 16));
        assert_eq!(l(24, 80, 100, true), (78, true, 8, false, 6));
        assert_eq!(l(24, 80, 4, true), (78, true, 8, false, 4));
        assert_eq!(l(12, 40, 100, false), (38, false, 0, false, 5));
        assert_eq!(l(12, 40, 100, true), (38, false, 0, true, 5));
        assert_eq!(l(8, 20, 100, false), (18, false, 0, false, 1));
        assert_eq!(l(8, 20, 100, true), (18, false, 0, true, 1));
        assert_eq!(l(18, 14, 100, true), (12, true, 0, true, 10));
    }

    #[test]
    fn boundaries() {
        assert!(!l(13, 80, 99, false).1);
        assert!(l(14, 80, 99, false).1);
        assert_eq!(l(80, 11, 9, false).0, 10);
        assert_eq!(l(80, 12, 9, false).0, 10);
        assert_eq!(l(80, 13, 9, false).0, 11);
        // 19 rows: preview 6 + border 2 leaves exactly 3 list rows
        assert!(l(14, 80, 99, true).3);
        assert!(!l(19, 80, 99, true).3);
        assert!(l(18, 80, 99, true).3);
        // tiny floor and empties
        assert_eq!(l(9, 80, 99, false).4, 2);
        assert_eq!(l(10, 80, 99, false).4, 3);
        assert_eq!(l(0, 0, 0, true), (10, false, 0, true, 0));
        assert_eq!(l(1, 1, 1, true).4, 1);
    }
}
