//! One frame of the agent picker, as a string.

use super::Picker;
use super::layout::{Banner, plan_layout, plan_window};
use super::model::{Agent, Row};
use crate::text::scrub_control_chars;
use crate::tui::boxdraw::{box_rule, box_rule_keep_start};
use crate::tui::style::Style;

/// Everything a frame depends on.
pub struct Screen<'a> {
    pub picker: &'a Picker,
    pub style: &'a Style,
    pub rows: usize,
    pub columns: usize,
    /// The current directory as the shell's `$PWD`, shown as "Launch in ...".
    pub cwd: &'a str,
    /// `$HOME`, shortened to `~` in the directory.
    pub home: Option<&'a str>,
    /// The terminal supports 24-bit color, for the banner.
    pub truecolor: bool,
    /// What the last key did, or why it did not work.
    pub message: &'a str,
    /// Where the list was scrolled to by the previous frame.
    pub first_visible: usize,
}

/// A drawn frame, starting with the clear-screen sequence, and the scroll position it chose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub text: String,
    pub first_visible: usize,
}

const LAUNCH_LABEL: &str = "Launch in ";
/// Width of the " ● 1   " that comes before the name on every agent row.
const ROW_PREFIX_WIDTH: i64 = 7;
const LAST_USED_TAG: &str = "   (Last used)";
const NOT_INSTALLED_TAG: &str = " (Not Installed)";
const LOGO: [&str; 3] = ["  ▄█  ▄█  ▄█", "▄█▀ ▄█▀ ▄█▀", "▀   ▀   ▀"];

/// The directory with `$HOME` as `~`, trimmed from the left to fit. Like the shell,
/// it counts characters.
fn launch_dir(cwd: &str, home: Option<&str>, columns: usize) -> String {
    let mut dir = cwd.to_string();
    if let Some(home) = home.filter(|h| !h.is_empty()) {
        if let Some(rest) = cwd.strip_prefix(home)
            && (rest.is_empty() || rest.starts_with('/'))
        {
            dir = format!("~{rest}");
        }
    }
    let len = dir.chars().count() as i64;
    let max = columns as i64 - 1 - LAUNCH_LABEL.len() as i64;
    if len > max {
        let keep = (max.max(2) - 1) as usize;
        let tail: String = dir
            .chars()
            .skip(len as usize - keep.min(len as usize))
            .collect();
        dir = format!("…{tail}");
    }
    dir
}

/// One agent row inside the box. The selected one is a bar between the borders.
fn agent_row(screen: &Screen, agent: &Agent, index: usize, inner: usize) -> String {
    let Style {
        dim, green, reset, ..
    } = *screen.style;
    let picker = screen.picker;
    let edge = format!("{dim}│{reset}");
    let shortcut = agent.shortcut.map_or("·".to_string(), |n| n.to_string());
    let (glyph, glyph_color, name_color) = if agent.binary.is_some() {
        ("●", green, "")
    } else {
        ("○", dim, dim)
    };
    let name = &agent.def.name;
    let name_len = name.chars().count() as i64;
    let mut tag = if picker.last_used == Some(index) {
        LAST_USED_TAG
    } else {
        ""
    };
    let mut pad = inner as i64 - ROW_PREFIX_WIDTH - name_len - tag.chars().count() as i64;
    // Drop the tag when the row is too narrow for it.
    if pad < 0 {
        tag = "";
        pad = (inner as i64 - ROW_PREFIX_WIDTH - name_len).max(0);
    }
    // The label is only drawn when it fits in what is left of the row, so the box edge stays
    // where it was; a row too narrow for it looks the way it did before the label existed.
    let mut label = "";
    if agent.binary.is_none() && pad >= NOT_INSTALLED_TAG.chars().count() as i64 {
        label = NOT_INSTALLED_TAG;
        pad -= NOT_INSTALLED_TAG.chars().count() as i64;
    }
    let pad = " ".repeat(pad as usize);
    if picker.selected == Some(index) {
        // The bar keeps the colors, so the text on it is black and not bold.
        let text = if green.is_empty() {
            ""
        } else {
            "\x1b[22m\x1b[30m"
        };
        let bar = screen.style.selected;
        format!(
            "{edge}{bar} {glyph_color}{glyph}{text} {shortcut:<3} {name}{label}{tag}{pad}{reset}{edge}\n"
        )
    } else {
        format!(
            "{edge} {glyph_color}{glyph}{reset} {shortcut:<3} {name_color}{name}{reset}{dim}{label}{tag}{pad}{reset}{edge}\n"
        )
    }
}

/// The selected agent: its description, a blank line, and the key hints.
fn detail_lines(screen: &Screen) -> String {
    let Style { dim, reset, .. } = *screen.style;
    let picker = screen.picker;
    let mut out = String::new();
    let selected = picker.selected_agent();
    let mut description = scrub_control_chars(selected.map_or("", |a| &a.def.description));
    if description.chars().count() > screen.columns.saturating_sub(1) {
        let keep = screen.columns.saturating_sub(2);
        description = format!("{}…", description.chars().take(keep).collect::<String>());
    }
    out += &format!(" {description}\n");
    out += "\n";
    let sep = format!("{dim}  {reset}");
    let hints: &[(&str, &str)] = if picker.filtering {
        &[
            ("type", "filter"),
            ("↑↓", "move"),
            ("enter", "launch"),
            ("ctrl+e", "args"),
            ("esc", "clear"),
        ]
    } else {
        &[
            ("j/k", "move"),
            ("enter", "launch"),
            ("1-9", "launch"),
            ("ctrl+e", "args"),
            ("/", "filter"),
        ]
    };
    let hints: Vec<String> = hints
        .iter()
        .map(|(k, t)| screen.style.key_hint(k, t))
        .collect();
    out += &format!(" {}\n", hints.join(&sep));
    out
}

/// Draw the whole screen: banner, launch directory, filter line, list, details and footer.
pub fn render(screen: &Screen) -> Frame {
    let Screen { picker, style, .. } = *screen;
    let Style {
        bold,
        dim,
        invert,
        accent,
        green,
        yellow,
        reset,
        ..
    } = *style;
    let layout = plan_layout(screen.rows, screen.columns, picker.view.len());
    let window = plan_window(
        &picker.view,
        picker.selected,
        screen.first_visible,
        layout.visible_rows,
    );
    let inner = layout.box_inner;
    let mut out = String::from("\x1b[2J\x1b[H\x1b[?25l");

    match layout.banner {
        Banner::Logo => {
            // Orange is the one fixed color; none with NO_COLOR.
            let color = match (green.is_empty(), screen.truecolor) {
                (true, _) => "",
                (false, true) => "\x1b[38;2;217;119;87m",
                (false, false) => "\x1b[38;5;173m",
            };
            for row in LOGO {
                out += &format!(" {color}{row}{reset}\n");
            }
        }
        Banner::Title => out += &format!("{accent}▌{reset}{bold}Rex Agent Launcher{reset}\n"),
    }
    let dir = launch_dir(screen.cwd, screen.home, screen.columns);
    out += &format!("{dim}{LAUNCH_LABEL}{dir}{reset}\n");
    if picker.filtering {
        out += &format!("{accent}/{reset}{}{invert} {reset}\n", picker.filter);
    } else {
        out += "\n";
    }

    let up_note = match window.above {
        0 => String::new(),
        n => format!("▲ {n} more"),
    };
    let down_note = match window.below {
        0 => String::new(),
        n => format!("▼ {n} more"),
    };
    let edge = format!("{dim}│{reset}");
    if picker.view.is_empty() {
        out += &box_rule(style, inner, '╭', '╮', "", "");
        out += "\n";
        // The shell's printf takes a negative width as its absolute value.
        let pad = (inner as i64 - 19 - picker.filter.chars().count() as i64).unsigned_abs();
        let pad = " ".repeat(pad as usize);
        out += &format!(
            "{edge} {dim}No agents match \"{}\"{pad}{reset}{edge}\n",
            picker.filter
        );
    }

    let mut top_done = false;
    for row in picker
        .view
        .iter()
        .enumerate()
        .skip(window.first_visible)
        .take_while(|(pos, _)| *pos <= window.last_visible)
        .map(|(_, row)| *row)
    {
        let (title, note) = match row {
            Row::Installed => (format!("Installed ({})", picker.installed_match_count), ""),
            Row::Missing => {
                let note = match (picker.filter.is_empty(), picker.show_missing) {
                    (false, _) => "",
                    (true, true) => "? hide",
                    (true, false) => "? show",
                };
                (
                    format!("Not installed ({})", picker.missing_match_count),
                    note,
                )
            }
            Row::Agent(index) => {
                // The list starts with an agent when the heading is scrolled off.
                if !top_done {
                    out += &box_rule(style, inner, '╭', '╮', "", &up_note);
                    out += "\n";
                    top_done = true;
                }
                if let Some(agent) = picker.agents.get(index) {
                    out += &agent_row(screen, agent, index, inner);
                }
                continue;
            }
        };
        if top_done {
            out += &box_rule_keep_start(style, inner, '├', '┤', &title, note);
        } else {
            let note = if up_note.is_empty() { note } else { &up_note };
            out += &box_rule_keep_start(style, inner, '╭', '╮', &title, note);
            top_done = true;
        }
        out += "\n";
    }
    out += &box_rule(style, inner, '╰', '╯', "", &down_note);
    out += "\n";

    out += &detail_lines(screen);
    if !screen.message.is_empty() {
        // The message can carry text from agents.conf.
        out += &format!(
            "\n {yellow}{}{reset}\n",
            scrub_control_chars(screen.message)
        );
    }
    Frame {
        text: out,
        first_visible: window.first_visible,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::picker::parse;

    // The expected frames were captured from the shell's `draw` (bin/agent-picker, with
    // `stty` faked for the size) for the same agents.conf, PATH, filter and size.
    const CONF: &str = "Alpha Agent|alpha|https://a.example|First agent description\n\
        Beta|beta,beta2|https://b.example|A very long description that will need to be cut when the terminal is narrow enough to cut it\n\
        Gamma Code|gamma|https://g.example\n\
        Delta Tool|zzdelta|https://d.example|Not installed one\n\
        Epsilon|zzeps|https://e.example|Another missing\n";

    fn picker() -> Picker {
        let defs = parse(CONF).agents;
        let mut picker = Picker::new(defs, |def| {
            matches!(def.candidates[0].as_str(), "alpha" | "beta" | "gamma")
                .then(|| def.candidates[0].clone())
        });
        picker.select_last_used("Beta");
        picker
    }

    fn frame(
        picker: &Picker,
        style: &Style,
        rows: usize,
        columns: usize,
        cwd: &str,
        message: &str,
    ) -> Frame {
        render(&Screen {
            picker,
            style,
            rows,
            columns,
            cwd,
            home: Some("/Users/me"),
            truecolor: true,
            message,
            first_visible: 0,
        })
    }

    fn check(expected: &[&str], frame: &Frame) {
        assert_eq!(frame.text, format!("{}\n", expected.join("\n")));
    }

    const CWD: &str = "/Users/me/work/project";

    const DEFAULT_80X24: &[&str] = &[
        "\x1b[2J\x1b[H\x1b[?25l \x1b[38;2;217;119;87m  ▄█  ▄█  ▄█\x1b[0m",
        " \x1b[38;2;217;119;87m▄█▀ ▄█▀ ▄█▀\x1b[0m",
        " \x1b[38;2;217;119;87m▀   ▀   ▀\x1b[0m",
        "\x1b[2mLaunch in ~/work/project\x1b[0m",
        "",
        "\x1b[2m╭\x1b[0m\x1b[2m─ \x1b[0m\x1b[1mInstalled (3)\x1b[0m\x1b[2m \x1b[0m\x1b[2m──────────────────────────────────────────────────────────────\x1b[0m\x1b[2m╮\x1b[0m",
        "\x1b[2m│\x1b[0m \x1b[32m●\x1b[0m 1   Alpha Agent\x1b[0m\x1b[2m                                                            \x1b[0m\x1b[2m│\x1b[0m",
        "\x1b[2m│\x1b[0m\x1b[44m\x1b[30m \x1b[32m●\x1b[22m\x1b[30m 2   Beta   (Last used)                                                     \x1b[0m\x1b[2m│\x1b[0m",
        "\x1b[2m│\x1b[0m \x1b[32m●\x1b[0m 3   Gamma Code\x1b[0m\x1b[2m                                                             \x1b[0m\x1b[2m│\x1b[0m",
        "\x1b[2m├\x1b[0m\x1b[2m─ \x1b[0m\x1b[1mNot installed (2)\x1b[0m\x1b[2m \x1b[0m\x1b[2m─────────────────────────────────────────────────\x1b[0m\x1b[2m \x1b[0m\x1b[2m? show\x1b[0m\x1b[2m ─\x1b[0m\x1b[2m┤\x1b[0m",
        "\x1b[2m╰\x1b[0m\x1b[2m──────────────────────────────────────────────────────────────────────────────\x1b[0m\x1b[2m╯\x1b[0m",
        " A very long description that will need to be cut when the terminal is narrow e…",
        "",
        " \x1b[34mj/k\x1b[0m\x1b[2m move\x1b[0m\x1b[2m  \x1b[0m\x1b[34menter\x1b[0m\x1b[2m launch\x1b[0m\x1b[2m  \x1b[0m\x1b[34m1-9\x1b[0m\x1b[2m launch\x1b[0m\x1b[2m  \x1b[0m\x1b[34mctrl+e\x1b[0m\x1b[2m args\x1b[0m\x1b[2m  \x1b[0m\x1b[34m/\x1b[0m\x1b[2m filter\x1b[0m",
    ];

    const DEFAULT_40X12: &[&str] = &[
        "\x1b[2J\x1b[H\x1b[?25l\x1b[34m▌\x1b[0m\x1b[1mRex Agent Launcher\x1b[0m",
        "\x1b[2mLaunch in ~/work/project\x1b[0m",
        "",
        "\x1b[2m╭\x1b[0m\x1b[2m─ \x1b[0m\x1b[1mInstalled (3)\x1b[0m\x1b[2m \x1b[0m\x1b[2m──────────────────────\x1b[0m\x1b[2m╮\x1b[0m",
        "\x1b[2m│\x1b[0m \x1b[32m●\x1b[0m 1   Alpha Agent\x1b[0m\x1b[2m                    \x1b[0m\x1b[2m│\x1b[0m",
        "\x1b[2m│\x1b[0m\x1b[44m\x1b[30m \x1b[32m●\x1b[22m\x1b[30m 2   Beta   (Last used)             \x1b[0m\x1b[2m│\x1b[0m",
        "\x1b[2m╰\x1b[0m\x1b[2m───────────────────────────\x1b[0m\x1b[2m \x1b[0m\x1b[2m▼ 1 more\x1b[0m\x1b[2m ─\x1b[0m\x1b[2m╯\x1b[0m",
        " A very long description that will need…",
        "",
        " \x1b[34mj/k\x1b[0m\x1b[2m move\x1b[0m\x1b[2m  \x1b[0m\x1b[34menter\x1b[0m\x1b[2m launch\x1b[0m\x1b[2m  \x1b[0m\x1b[34m1-9\x1b[0m\x1b[2m launch\x1b[0m\x1b[2m  \x1b[0m\x1b[34mctrl+e\x1b[0m\x1b[2m args\x1b[0m\x1b[2m  \x1b[0m\x1b[34m/\x1b[0m\x1b[2m filter\x1b[0m",
    ];

    const DEFAULT_20X8: &[&str] = &[
        "\x1b[2J\x1b[H\x1b[?25l\x1b[34m▌\x1b[0m\x1b[1mRex Agent Launcher\x1b[0m",
        "\x1b[2mLaunch in …/project\x1b[0m",
        "",
        "\x1b[2m╭\x1b[0m\x1b[2m─ \x1b[0m\x1b[1mInstalled (3)\x1b[0m\x1b[2m \x1b[0m\x1b[2m──\x1b[0m\x1b[2m╮\x1b[0m",
        "\x1b[2m│\x1b[0m \x1b[32m●\x1b[0m 1   Alpha Agent\x1b[0m\x1b[2m\x1b[0m\x1b[2m│\x1b[0m",
        "\x1b[2m│\x1b[0m\x1b[44m\x1b[30m \x1b[32m●\x1b[22m\x1b[30m 2   Beta       \x1b[0m\x1b[2m│\x1b[0m",
        "\x1b[2m╰\x1b[0m\x1b[2m───────\x1b[0m\x1b[2m \x1b[0m\x1b[2m▼ 1 more\x1b[0m\x1b[2m ─\x1b[0m\x1b[2m╯\x1b[0m",
        " A very long descri…",
        "",
        " \x1b[34mj/k\x1b[0m\x1b[2m move\x1b[0m\x1b[2m  \x1b[0m\x1b[34menter\x1b[0m\x1b[2m launch\x1b[0m\x1b[2m  \x1b[0m\x1b[34m1-9\x1b[0m\x1b[2m launch\x1b[0m\x1b[2m  \x1b[0m\x1b[34mctrl+e\x1b[0m\x1b[2m args\x1b[0m\x1b[2m  \x1b[0m\x1b[34m/\x1b[0m\x1b[2m filter\x1b[0m",
    ];

    const DEFAULT_14X18: &[&str] = &[
        "\x1b[2J\x1b[H\x1b[?25l \x1b[38;2;217;119;87m  ▄█  ▄█  ▄█\x1b[0m",
        " \x1b[38;2;217;119;87m▄█▀ ▄█▀ ▄█▀\x1b[0m",
        " \x1b[38;2;217;119;87m▀   ▀   ▀\x1b[0m",
        "\x1b[2mLaunch in …ct\x1b[0m",
        "",
        "\x1b[2m╭\x1b[0m\x1b[2m─ \x1b[0m\x1b[1mInstall…\x1b[0m\x1b[2m \x1b[0m\x1b[2m─\x1b[0m\x1b[2m╮\x1b[0m",
        "\x1b[2m│\x1b[0m \x1b[32m●\x1b[0m 1   Alpha Agent\x1b[0m\x1b[2m\x1b[0m\x1b[2m│\x1b[0m",
        "\x1b[2m│\x1b[0m\x1b[44m\x1b[30m \x1b[32m●\x1b[22m\x1b[30m 2   Beta \x1b[0m\x1b[2m│\x1b[0m",
        "\x1b[2m│\x1b[0m \x1b[32m●\x1b[0m 3   Gamma Code\x1b[0m\x1b[2m\x1b[0m\x1b[2m│\x1b[0m",
        "\x1b[2m├\x1b[0m\x1b[2m─ \x1b[0m\x1b[1mNot ins…\x1b[0m\x1b[2m \x1b[0m\x1b[2m─\x1b[0m\x1b[2m┤\x1b[0m",
        "\x1b[2m╰\x1b[0m\x1b[2m────────────\x1b[0m\x1b[2m╯\x1b[0m",
        " A very long …",
        "",
        " \x1b[34mj/k\x1b[0m\x1b[2m move\x1b[0m\x1b[2m  \x1b[0m\x1b[34menter\x1b[0m\x1b[2m launch\x1b[0m\x1b[2m  \x1b[0m\x1b[34m1-9\x1b[0m\x1b[2m launch\x1b[0m\x1b[2m  \x1b[0m\x1b[34mctrl+e\x1b[0m\x1b[2m args\x1b[0m\x1b[2m  \x1b[0m\x1b[34m/\x1b[0m\x1b[2m filter\x1b[0m",
    ];

    const FILTERING_MISSING_AGENT: &[&str] = &[
        "\x1b[2J\x1b[H\x1b[?25l \x1b[38;2;217;119;87m  ▄█  ▄█  ▄█\x1b[0m",
        " \x1b[38;2;217;119;87m▄█▀ ▄█▀ ▄█▀\x1b[0m",
        " \x1b[38;2;217;119;87m▀   ▀   ▀\x1b[0m",
        "\x1b[2mLaunch in ~/work/project\x1b[0m",
        "\x1b[34m/\x1b[0md\x1b[7m \x1b[0m",
        "\x1b[2m╭\x1b[0m\x1b[2m─ \x1b[0m\x1b[1mNot installed (1)\x1b[0m\x1b[2m \x1b[0m\x1b[2m──────────────────────────────────────\x1b[0m\x1b[2m╮\x1b[0m",
        "\x1b[2m│\x1b[0m\x1b[44m\x1b[30m \x1b[2m○\x1b[22m\x1b[30m ·   Delta Tool (Not Installed)                         \x1b[0m\x1b[2m│\x1b[0m",
        "\x1b[2m╰\x1b[0m\x1b[2m──────────────────────────────────────────────────────────\x1b[0m\x1b[2m╯\x1b[0m",
        " Not installed one",
        "",
        " \x1b[34mtype\x1b[0m\x1b[2m filter\x1b[0m\x1b[2m  \x1b[0m\x1b[34m↑↓\x1b[0m\x1b[2m move\x1b[0m\x1b[2m  \x1b[0m\x1b[34menter\x1b[0m\x1b[2m launch\x1b[0m\x1b[2m  \x1b[0m\x1b[34mctrl+e\x1b[0m\x1b[2m args\x1b[0m\x1b[2m  \x1b[0m\x1b[34mesc\x1b[0m\x1b[2m clear\x1b[0m",
    ];

    const NOTHING_MATCHES: &[&str] = &[
        "\x1b[2J\x1b[H\x1b[?25l \x1b[38;2;217;119;87m  ▄█  ▄█  ▄█\x1b[0m",
        " \x1b[38;2;217;119;87m▄█▀ ▄█▀ ▄█▀\x1b[0m",
        " \x1b[38;2;217;119;87m▀   ▀   ▀\x1b[0m",
        "\x1b[2mLaunch in ~/work/project\x1b[0m",
        "\x1b[34m/\x1b[0mzz\x1b[7m \x1b[0m",
        "\x1b[2m╭\x1b[0m\x1b[2m────────────────────────────\x1b[0m\x1b[2m╮\x1b[0m",
        "\x1b[2m│\x1b[0m \x1b[2mNo agents match \"zz\"       \x1b[0m\x1b[2m│\x1b[0m",
        "\x1b[2m╰\x1b[0m\x1b[2m────────────────────────────\x1b[0m\x1b[2m╯\x1b[0m",
        " ",
        "",
        " \x1b[34mtype\x1b[0m\x1b[2m filter\x1b[0m\x1b[2m  \x1b[0m\x1b[34m↑↓\x1b[0m\x1b[2m move\x1b[0m\x1b[2m  \x1b[0m\x1b[34menter\x1b[0m\x1b[2m launch\x1b[0m\x1b[2m  \x1b[0m\x1b[34mctrl+e\x1b[0m\x1b[2m args\x1b[0m\x1b[2m  \x1b[0m\x1b[34mesc\x1b[0m\x1b[2m clear\x1b[0m",
    ];

    const SCROLLED_LIST: &[&str] = &[
        "\x1b[2J\x1b[H\x1b[?25l\x1b[34m▌\x1b[0m\x1b[1mRex Agent Launcher\x1b[0m",
        "\x1b[2mLaunch in ~/work/project\x1b[0m",
        "",
        "\x1b[2m╭\x1b[0m\x1b[2m─ \x1b[0m\x1b[1mNot installed (2)\x1b[0m\x1b[2m \x1b[0m\x1b[2m───────\x1b[0m\x1b[2m \x1b[0m\x1b[2m▲ 3 more\x1b[0m\x1b[2m ─\x1b[0m\x1b[2m╮\x1b[0m",
        "\x1b[2m│\x1b[0m \x1b[2m○\x1b[0m ·   \x1b[2mDelta Tool\x1b[0m\x1b[2m (Not Installed)     \x1b[0m\x1b[2m│\x1b[0m",
        "\x1b[2m│\x1b[0m\x1b[44m\x1b[30m \x1b[2m○\x1b[22m\x1b[30m ·   Epsilon (Not Installed)        \x1b[0m\x1b[2m│\x1b[0m",
        "\x1b[2m╰\x1b[0m\x1b[2m──────────────────────────────────────\x1b[0m\x1b[2m╯\x1b[0m",
        " Another missing",
        "",
        " \x1b[34mj/k\x1b[0m\x1b[2m move\x1b[0m\x1b[2m  \x1b[0m\x1b[34menter\x1b[0m\x1b[2m launch\x1b[0m\x1b[2m  \x1b[0m\x1b[34m1-9\x1b[0m\x1b[2m launch\x1b[0m\x1b[2m  \x1b[0m\x1b[34mctrl+e\x1b[0m\x1b[2m args\x1b[0m\x1b[2m  \x1b[0m\x1b[34m/\x1b[0m\x1b[2m filter\x1b[0m",
    ];

    const MESSAGE_AND_LONG_DIR: &[&str] = &[
        "\x1b[2J\x1b[H\x1b[?25l \x1b[38;2;217;119;87m  ▄█  ▄█  ▄█\x1b[0m",
        " \x1b[38;2;217;119;87m▄█▀ ▄█▀ ▄█▀\x1b[0m",
        " \x1b[38;2;217;119;87m▀   ▀   ▀\x1b[0m",
        "\x1b[2mLaunch in …/project/dir\x1b[0m",
        "",
        "\x1b[2m╭\x1b[0m\x1b[2m─ \x1b[0m\x1b[1mInstalled (3)\x1b[0m\x1b[2m \x1b[0m\x1b[2m──────\x1b[0m\x1b[2m╮\x1b[0m",
        "\x1b[2m│\x1b[0m \x1b[32m●\x1b[0m 1   Alpha Agent\x1b[0m\x1b[2m    \x1b[0m\x1b[2m│\x1b[0m",
        "\x1b[2m│\x1b[0m\x1b[44m\x1b[30m \x1b[32m●\x1b[22m\x1b[30m 2   Beta           \x1b[0m\x1b[2m│\x1b[0m",
        "\x1b[2m│\x1b[0m \x1b[32m●\x1b[0m 3   Gamma Code\x1b[0m\x1b[2m     \x1b[0m\x1b[2m│\x1b[0m",
        "\x1b[2m├\x1b[0m\x1b[2m─ \x1b[0m\x1b[1mNot installed (2)\x1b[0m\x1b[2m \x1b[0m\x1b[2m──\x1b[0m\x1b[2m┤\x1b[0m",
        "\x1b[2m╰\x1b[0m\x1b[2m──────────────────────\x1b[0m\x1b[2m╯\x1b[0m",
        " A very long descriptio…",
        "",
        " \x1b[34mj/k\x1b[0m\x1b[2m move\x1b[0m\x1b[2m  \x1b[0m\x1b[34menter\x1b[0m\x1b[2m launch\x1b[0m\x1b[2m  \x1b[0m\x1b[34m1-9\x1b[0m\x1b[2m launch\x1b[0m\x1b[2m  \x1b[0m\x1b[34mctrl+e\x1b[0m\x1b[2m args\x1b[0m\x1b[2m  \x1b[0m\x1b[34m/\x1b[0m\x1b[2m filter\x1b[0m",
        "",
        " \x1b[33mDelta Tool is not installed.\x1b[0m",
    ];

    const NO_COLOR: &[&str] = &[
        "\x1b[2J\x1b[H\x1b[?25l   ▄█  ▄█  ▄█\x1b[0m",
        " ▄█▀ ▄█▀ ▄█▀\x1b[0m",
        " ▀   ▀   ▀\x1b[0m",
        "\x1b[2mLaunch in ~/work/project\x1b[0m",
        "",
        "\x1b[2m╭\x1b[0m\x1b[2m─ \x1b[0m\x1b[1mInstalled (3)\x1b[0m\x1b[2m \x1b[0m\x1b[2m────────────\x1b[0m\x1b[2m╮\x1b[0m",
        "\x1b[2m│\x1b[0m ●\x1b[0m 1   Alpha Agent\x1b[0m\x1b[2m          \x1b[0m\x1b[2m│\x1b[0m",
        "\x1b[2m│\x1b[0m\x1b[7m ● 2   Beta   (Last used)   \x1b[0m\x1b[2m│\x1b[0m",
        "\x1b[2m│\x1b[0m ●\x1b[0m 3   Gamma Code\x1b[0m\x1b[2m           \x1b[0m\x1b[2m│\x1b[0m",
        "\x1b[2m├\x1b[0m\x1b[2m─ \x1b[0m\x1b[1mNot installed (2)\x1b[0m\x1b[2m \x1b[0m\x1b[2m────────\x1b[0m\x1b[2m┤\x1b[0m",
        "\x1b[2m╰\x1b[0m\x1b[2m────────────────────────────\x1b[0m\x1b[2m╯\x1b[0m",
        " A very long description that…",
        "",
        " j/k\x1b[0m\x1b[2m move\x1b[0m\x1b[2m  \x1b[0menter\x1b[0m\x1b[2m launch\x1b[0m\x1b[2m  \x1b[0m1-9\x1b[0m\x1b[2m launch\x1b[0m\x1b[2m  \x1b[0mctrl+e\x1b[0m\x1b[2m args\x1b[0m\x1b[2m  \x1b[0m/\x1b[0m\x1b[2m filter\x1b[0m",
    ];

    #[test]
    fn frames_at_three_sizes() {
        let (picker, style) = (picker(), Style::new(true));
        check(DEFAULT_80X24, &frame(&picker, &style, 24, 80, CWD, ""));
        check(DEFAULT_40X12, &frame(&picker, &style, 12, 40, CWD, ""));
        check(DEFAULT_20X8, &frame(&picker, &style, 8, 20, CWD, ""));
    }

    #[test]
    fn frame_at_14x18() {
        let (picker, style) = (picker(), Style::new(true));
        check(DEFAULT_14X18, &frame(&picker, &style, 18, 14, CWD, ""));
    }

    #[test]
    fn selected_row_colors() {
        let picker = picker();
        let text = frame(&picker, &Style::new(true), 24, 80, CWD, "").text;
        // Beta is selected and last used: bar, green glyph, then black unbolded text.
        assert!(text.contains(
            "\x1b[2m│\x1b[0m\x1b[44m\x1b[30m \x1b[32m●\x1b[22m\x1b[30m 2   Beta   (Last used)"
        ));
        let text = frame(&picker, &Style::new(false), 24, 80, CWD, "").text;
        assert!(text.contains("\x1b[2m│\x1b[0m\x1b[7m ● 2   Beta   (Last used)"));
    }

    #[test]
    fn filtering_a_missing_agent() {
        let mut picker = picker();
        picker.start_filter();
        picker.append_to_filter('d');
        check(
            FILTERING_MISSING_AGENT,
            &frame(&picker, &Style::new(true), 24, 60, CWD, ""),
        );
    }

    #[test]
    fn nothing_matches() {
        let mut picker = picker();
        picker.start_filter();
        picker.append_to_filter('z');
        picker.append_to_filter('z');
        check(
            NOTHING_MATCHES,
            &frame(&picker, &Style::new(true), 24, 30, CWD, ""),
        );
    }

    #[test]
    fn scrolled_list() {
        let mut picker = picker();
        picker.toggle_missing();
        picker.selected = Some(3);
        let frame = frame(&picker, &Style::new(true), 10, 40, CWD, "");
        check(SCROLLED_LIST, &frame);
        assert!(frame.first_visible > 0);
    }

    #[test]
    fn message_and_long_directory() {
        let dir = "/Users/me/work/a/very/long/project/dir";
        let frame = frame(
            &picker(),
            &Style::new(true),
            24,
            24,
            dir,
            "Delta Tool is not installed.",
        );
        check(MESSAGE_AND_LONG_DIR, &frame);
    }

    #[test]
    fn no_color_has_no_logo_color() {
        check(
            NO_COLOR,
            &frame(&picker(), &Style::new(false), 24, 30, CWD, ""),
        );
    }

    #[test]
    fn logo_uses_256_colors_without_truecolor() {
        let picker = picker();
        let style = Style::new(true);
        let screen = Screen {
            picker: &picker,
            style: &style,
            rows: 24,
            columns: 80,
            cwd: CWD,
            home: None,
            truecolor: false,
            message: "",
            first_visible: 0,
        };
        let text = render(&screen).text;
        assert!(text.contains(" \x1b[38;5;173m  ▄█  ▄█  ▄█\x1b[0m\n"));
        assert!(text.contains("Launch in /Users/me/work/project"));
    }

    #[test]
    fn hostile_text_cannot_inject_escapes() {
        let shown = frame(
            &picker(),
            &Style::new(true),
            24,
            80,
            CWD,
            "Not installed: https://u\x1b[2J",
        );
        assert!(
            shown
                .text
                .contains(" \x1b[33mNot installed: https://u [2J\x1b[0m")
        );
    }

    /// The row of `name` in the frame, up to the end of its line.
    fn row_of<'a>(text: &'a str, name: &str) -> &'a str {
        text.lines().find(|l| l.contains(name)).unwrap()
    }

    #[test]
    fn a_missing_agent_is_labelled_and_the_box_edge_stays_put() {
        let mut picker = picker();
        picker.toggle_missing();
        let style = Style::new(true);
        let plain = |text: &str| {
            let mut out = String::new();
            let mut chars = text.chars();
            while let Some(c) = chars.next() {
                if c == '\x1b' {
                    chars.by_ref().find(|c| c.is_ascii_alphabetic());
                } else {
                    out.push(c);
                }
            }
            out
        };
        // Every row has the width of the box, with or without room for the label.
        for columns in [80, 40, 35, 34, 30, 20] {
            let text = frame(&picker, &style, 40, columns, CWD, "").text;
            let inner = columns.saturating_sub(2).max(10);
            for name in ["Delta Tool", "Epsilon", "Alpha Agent"] {
                let row = plain(row_of(&text, name));
                assert_eq!(row.chars().count(), inner + 2, "{columns}: {row:?}");
            }
        }
        // Where even the names overflow the box (as in the shell) there is no label.
        for columns in [14, 4] {
            let text = frame(&picker, &style, 40, columns, CWD, "").text;
            assert!(!text.contains("Not Installed"), "{columns}");
        }
        let wide = frame(&picker, &style, 40, 80, CWD, "").text;
        assert!(plain(row_of(&wide, "Delta Tool")).contains("Delta Tool (Not Installed) "));
        assert!(!row_of(&wide, "Alpha Agent").contains("Not Installed"));
        // Delta Tool (10) + the label (16) + the prefix (7) = 33 is the narrowest box with it.
        let fits = frame(&picker, &style, 40, 35, CWD, "").text;
        assert!(row_of(&fits, "Delta Tool").contains("(Not Installed)"));
        let cut = frame(&picker, &style, 40, 34, CWD, "").text;
        assert!(!row_of(&cut, "Delta Tool").contains("Not Installed"));
    }
}
