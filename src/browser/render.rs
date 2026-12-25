//! One frame of the session browser, as a string.

use super::preview::build_preview;
use super::{Browser, Entry, plan_layout, plan_window};
use crate::handoff::AgentKind;
use crate::text::{display_width, fit_width, format_age};
use crate::tui::boxdraw::box_rule;
use crate::tui::style::Style;

/// What the frame shows that is read from the sessions, and read only when a row
/// is drawn, so opening the browser does not read every transcript.
pub(crate) trait Details {
    /// The title of a session as one line, or its id when it has none.
    fn title(&mut self, session: usize) -> String;
    /// The directory of a project, with the home directory shortened to `~`.
    fn project_label(&mut self, project: usize) -> String;
    /// The latest messages of a session, as `you: ...` and `ai: ...` lines.
    fn messages(&mut self, session: usize) -> Vec<String>;
}

/// Everything a frame depends on besides the details.
pub(crate) struct Screen<'a> {
    pub(crate) browser: &'a Browser,
    pub(crate) style: &'a Style,
    pub(crate) rows: usize,
    pub(crate) columns: usize,
    pub(crate) previewing: bool,
    /// Where the list was scrolled to by the previous frame.
    pub(crate) first_visible: usize,
    /// What the last key did, or why it did not work.
    pub(crate) message: &'a str,
    /// The message is good news (green) and not a problem (yellow).
    pub(crate) message_ok: bool,
    /// The current time in epoch seconds, for the ages.
    pub(crate) now: u64,
}

/// A drawn frame, starting with the clear-screen sequence, and the scroll position it chose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Frame {
    pub(crate) text: String,
    pub(crate) first_visible: usize,
}

/// Columns a session row spends on the border, the age and the spaces around it.
const ROW_PREFIX_WIDTH: usize = 6;
/// Terminal columns from which the footer shows all its hints.
const FULL_HINTS_MIN_COLUMNS: usize = 46;
/// Terminal columns from which the footer shows at least three hints.
const SHORT_HINTS_MIN_COLUMNS: usize = 36;
/// Below this many terminal rows the notice for a hidden preview is left out.
const TINY_ROWS: usize = 10;

fn section_title(agent: AgentKind) -> &'static str {
    match agent {
        AgentKind::Claude => "Claude Sessions",
        AgentKind::OpenCode => "OpenCode Sessions",
        AgentKind::Pi => "Pi Sessions",
    }
}

/// Draw the whole screen: title, list, detail line, preview, notice and footer.
pub(crate) fn render(screen: &Screen, details: &mut impl Details) -> Frame {
    let Screen { browser, style, .. } = *screen;
    let layout = plan_layout(
        screen.rows,
        screen.columns,
        browser.view.len(),
        screen.previewing,
    );
    let selected = browser.selected.unwrap_or(0);
    let window = plan_window(
        &browser.view,
        selected,
        screen.first_visible,
        layout.visible_rows,
    );
    let inner = layout.box_inner;
    let Style {
        bold,
        dim,
        accent,
        yellow,
        reset,
        ..
    } = style;
    let edge = format!("{dim}│{reset}");
    let mut out = String::from("\x1b[2J\x1b[H\x1b[?25l");

    // Title and subtitle.
    let title = match browser.agents.as_slice() {
        [only] => section_title(*only),
        _ => "Sessions",
    };
    out += &format!("{accent}▌{reset}{bold}{title}{reset}\n");
    if layout.show_subtitle {
        let subtitle = fit_width(
            "Copy a prompt that points an agent at one",
            screen.columns.saturating_sub(1),
        );
        out += &format!("{dim}{subtitle}{reset}\n");
    }

    // The list.
    let up_note = match window.above {
        0 => String::new(),
        n => format!("▲ {n} more"),
    };
    let down_note = match window.below {
        0 => String::new(),
        n => format!("▼ {n} more"),
    };
    let mut top_done = false;
    for entry in browser
        .view
        .iter()
        .take(window.last_visible + 1)
        .skip(window.first_visible)
    {
        let (left, right) = if top_done {
            ('├', '┤')
        } else {
            ('╭', '╮')
        };
        match *entry {
            Entry::Section(agent) => {
                let note = if top_done { "" } else { &up_note };
                out += &box_rule(style, inner, left, right, "", note);
                out += "\n";
                top_done = true;
                let title = fit_width(section_title(agent), inner.saturating_sub(2));
                let pad = " ".repeat(inner.saturating_sub(2 + display_width(&title)));
                out += &format!("{edge} {bold}{accent}{title}{reset}{pad} {edge}\n");
            }
            Entry::Project(project) => {
                let count = browser.projects.get(project).map_or(0, |p| p.session_count);
                let label = format!("{} ({count})", details.project_label(project));
                let note = if top_done { "" } else { &up_note };
                out += &box_rule(style, inner, left, right, &label, note);
                out += "\n";
                top_done = true;
            }
            Entry::Session(index) => {
                // The list starts with a session when its heading is scrolled off.
                if !top_done {
                    out += &box_rule(style, inner, '╭', '╮', "", &up_note);
                    out += "\n";
                    top_done = true;
                }
                let time = browser.sessions.get(index).map_or(0, |s| s.time);
                let age = format!("{:<4}", format_age(screen.now, time));
                let room = inner.saturating_sub(ROW_PREFIX_WIDTH + 1).max(1);
                let title = fit_width(&details.title(index), room);
                let pad = " ".repeat((room + 1).saturating_sub(display_width(&title)));
                if browser.selected == Some(index) {
                    let bar = style.selected;
                    out += &format!("{edge}{bar} {age} {title}{pad}{reset}{edge}\n");
                } else {
                    out += &format!("{edge} {dim}{age}{reset} {title}{pad}{edge}\n");
                }
            }
        }
    }
    out += &box_rule(style, inner, '╰', '╯', "", &down_note);
    out += "\n";

    // The id of the selected session and when it was last used.
    if let Some(session) = browser.selected.and_then(|s| browser.sessions.get(s)) {
        let age = match format_age(screen.now, session.time).as_str() {
            "now" => "just now".to_string(),
            age => format!("{age} ago"),
        };
        let text = fit_width(
            &format!("{}  {age}", session.id),
            screen.columns.saturating_sub(2),
        );
        out += &format!(" {dim}{text}{reset}\n");
    }

    // The preview.
    if screen.previewing && !layout.preview_hidden {
        let messages = browser
            .selected
            .map_or_else(Vec::new, |s| details.messages(s));
        let lines = build_preview(style, inner, &messages, layout.preview_rows);
        out += &box_rule(style, inner, '╭', '╮', "Preview", "");
        out += "\n";
        for (plain, colored) in lines.plain.iter().zip(&lines.colored) {
            let pad = " ".repeat(inner.saturating_sub(2 + display_width(plain)));
            out += &format!("{edge} {colored}{pad} {edge}\n");
        }
        out += &box_rule(style, inner, '╰', '╯', "", "");
        out += "\n";
    }

    // The notice: why there is no preview, or what the last key did.
    if layout.preview_hidden && screen.rows >= TINY_ROWS {
        out += &format!(" {yellow}Too short for a preview{reset}\n");
    } else if !screen.message.is_empty() {
        let color = if screen.message_ok {
            style.green
        } else {
            yellow
        };
        out += &format!(" {color}{}{reset}\n", screen.message);
    }

    // The footer loses its first hints as the terminal gets narrow.
    let sep = format!("{dim}  {reset}");
    let mut hints = Vec::new();
    if screen.columns >= FULL_HINTS_MIN_COLUMNS {
        hints.push(style.key_hint("j/k", "move"));
    }
    if screen.columns >= SHORT_HINTS_MIN_COLUMNS {
        hints.push(style.key_hint("space", "preview"));
    }
    hints.push(style.key_hint("enter", "copy"));
    hints.push(style.key_hint("q", "quit"));
    out += &format!(" {}\n", hints.join(&sep));

    Frame {
        text: out,
        first_visible: window.first_visible,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 1_000_000;

    struct Fake;

    impl Details for Fake {
        fn title(&mut self, session: usize) -> String {
            format!("title {session}")
        }
        fn project_label(&mut self, project: usize) -> String {
            format!("~/project{project}")
        }
        fn messages(&mut self, _session: usize) -> Vec<String> {
            vec!["you: hello there".into(), "ai: hi".into()]
        }
    }

    fn browser(sessions_per_project: &[usize], agents: Vec<AgentKind>) -> Browser {
        let mut b = Browser::new(agents.clone());
        for (project, &count) in sessions_per_project.iter().enumerate() {
            for n in 0..count {
                let agent = agents[project % agents.len()];
                // 3.5 hours ago for the first session, 2.5 days for the others.
                let age = if n == 0 { 12_600 } else { 216_000 };
                b.add_session(
                    agent,
                    &format!("p{project}"),
                    "ref",
                    &format!("id{project}{n}"),
                    NOW - age,
                );
            }
        }
        b.order_projects(|_| String::new());
        b.build_view();
        b.select_first_listed();
        b
    }

    fn frame(
        b: &Browser,
        rows: usize,
        columns: usize,
        previewing: bool,
        first: usize,
        message: &str,
    ) -> Frame {
        let style = Style::new(false);
        let screen = Screen {
            browser: b,
            style: &style,
            rows,
            columns,
            previewing,
            first_visible: first,
            message,
            message_ok: true,
            now: NOW,
        };
        render(&screen, &mut Fake)
    }

    /// The frame without escape sequences, to read the layout.
    fn plain(frame: &Frame) -> String {
        let mut out = String::new();
        let mut chars = frame.text.chars();
        while let Some(c) = chars.next() {
            if c == '\x1b' {
                for e in chars.by_ref() {
                    if e.is_ascii_alphabetic() {
                        break;
                    }
                }
            } else {
                out.push(c);
            }
        }
        out
    }

    /// The frames below were reasoned from the shell's `draw`, not captured from it.
    fn lines(frame: &Frame) -> Vec<String> {
        plain(frame).lines().map(str::to_string).collect()
    }

    fn two_agents() -> Browser {
        browser(&[2, 1], vec![AgentKind::Claude, AgentKind::Pi])
    }

    #[test]
    fn full_size() {
        let f = frame(&two_agents(), 24, 80, false, 0, "");
        assert!(f.text.starts_with("\x1b[2J\x1b[H\x1b[?25l"));
        assert!(f.text.ends_with('\n'));
        let rule = "─".repeat(78);
        assert_eq!(
            lines(&f),
            [
                "▌Sessions".to_string(),
                "Copy a prompt that points an agent at one".to_string(),
                format!("╭{rule}╮"),
                format!("│ Claude Sessions{}│", " ".repeat(62)),
                format!("├─ ~/project0 (2) {}┤", "─".repeat(61)),
                format!("│ 3h   title 0{}│", " ".repeat(65)),
                format!("│ 2d   title 1{}│", " ".repeat(65)),
                format!("├{rule}┤"),
                format!("│ Pi Sessions{}│", " ".repeat(66)),
                format!("├─ ~/project1 (1) {}┤", "─".repeat(61)),
                format!("│ 3h   title 2{}│", " ".repeat(65)),
                format!("╰{rule}╯"),
                " id00  3h ago".to_string(),
                " j/k move  space preview  enter copy  q quit".to_string(),
            ]
        );
        assert_eq!(f.first_visible, 0);
    }

    #[test]
    fn forty_by_twelve_has_no_subtitle_and_a_down_note() {
        let f = frame(&two_agents(), 12, 40, false, 0, "Copied");
        assert_eq!(
            lines(&f),
            [
                "▌Sessions",
                "╭──────────────────────────────────────╮",
                "│ Claude Sessions                      │",
                "├─ ~/project0 (2) ─────────────────────┤",
                "│ 3h   title 0                         │",
                "│ 2d   title 1                         │",
                "╰─────────────────────────── ▼ 1 more ─╯",
                " id00  3h ago",
                " Copied",
                " space preview  enter copy  q quit",
            ]
        );
    }

    #[test]
    fn twenty_by_eight_is_tiny() {
        let f = frame(&two_agents(), 8, 20, false, 0, "");
        assert_eq!(
            lines(&f),
            [
                "▌Sessions",
                "╭──────────────────╮",
                "│ 3h   title 0     │",
                "╰─────── ▼ 2 more ─╯",
                " id00  3h ago",
                " enter copy  q quit",
            ]
        );
    }

    #[test]
    fn scrolled_list_has_both_notes() {
        let mut b = browser(&[4, 1], vec![AgentKind::Claude, AgentKind::Pi]);
        b.select_last_listed();
        let f = frame(&b, 11, 40, false, 0, "");
        assert_eq!(f.first_visible, 5);
        assert_eq!(
            lines(&f),
            [
                "▌Sessions",
                "╭─────────────────────────── ▲ 3 more ─╮",
                "│ 2d   title 3                         │",
                "├──────────────────────────────────────┤",
                "│ Pi Sessions                          │",
                "├─ ~/project1 (1) ─────────────────────┤",
                "│ 3h   title 4                         │",
                "╰──────────────────────────────────────╯",
                " id10  3h ago",
                " space preview  enter copy  q quit",
            ]
        );
        // The scroll position is kept while the selection stays in view.
        assert_eq!(
            frame(&b, 11, 40, false, f.first_visible, "").first_visible,
            5
        );
    }

    #[test]
    fn preview_open() {
        let f = frame(&two_agents(), 24, 40, true, 0, "");
        let got = lines(&f);
        let at = got.iter().position(|l| l == " id00  3h ago").unwrap();
        assert_eq!(
            got[at..],
            [
                " id00  3h ago",
                "╭─ Preview ────────────────────────────╮",
                "│                                      │",
                "│                                      │",
                "│                                      │",
                "│                                      │",
                "│                                      │",
                "│                                      │",
                "│ you hello there                      │",
                "│ ai  hi                               │",
                "╰──────────────────────────────────────╯",
                " space preview  enter copy  q quit",
            ]
        );
    }

    #[test]
    fn too_short_for_a_preview() {
        let f = frame(&two_agents(), 12, 40, true, 0, "ignored");
        let got = lines(&f);
        assert_eq!(
            got[7..],
            [
                " id00  3h ago",
                " Too short for a preview",
                " space preview  enter copy  q quit"
            ]
        );
    }

    #[test]
    fn selected_row_is_a_bar_and_messages_have_colors() {
        let b = two_agents();
        let style = Style::new(true);
        let mut screen = Screen {
            browser: &b,
            style: &style,
            rows: 24,
            columns: 20,
            previewing: false,
            first_visible: 0,
            message: "Copied",
            message_ok: true,
            now: NOW,
        };
        let text = render(&screen, &mut Fake).text;
        assert!(
            text.contains(
                "\x1b[2m│\x1b[0m\x1b[44m\x1b[30m 3h   title 0     \x1b[0m\x1b[2m│\x1b[0m\n"
            )
        );
        assert!(text.contains(" \x1b[32mCopied\x1b[0m\n"));
        screen.message_ok = false;
        assert!(
            render(&screen, &mut Fake)
                .text
                .contains(" \x1b[33mCopied\x1b[0m\n")
        );
    }
}
