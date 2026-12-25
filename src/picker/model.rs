//! The agents, the filter, the rows and the selection.

use super::config::AgentDef;

/// An agent from the config, and whether it is installed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Agent {
    pub(crate) def: AgentDef,
    /// The binary found on PATH, `None` when it is not installed.
    pub(crate) binary: Option<String>,
    /// 1 to 9 for the first nine installed agents.
    pub shortcut: Option<u8>,
}

/// One row of the list, top to bottom. Only an `Agent` can be selected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Row {
    /// The heading of the installed group.
    Installed,
    /// The heading of the group that is not installed.
    Missing,
    /// An agent, by index into `Picker::agents`.
    Agent(usize),
}

/// Everything the picker shows and what is selected.
#[derive(Debug, Clone)]
pub struct Picker {
    /// Every agent in the config, installed or not, in list order.
    pub agents: Vec<Agent>,
    /// The rows on screen, top to bottom.
    pub view: Vec<Row>,
    /// Index into `agents`, `None` when nothing matches the filter.
    pub selected: Option<usize>,
    /// The not installed group is expanded.
    pub show_missing: bool,
    /// The user is typing a filter.
    pub filtering: bool,
    /// What has been typed so far to narrow the list.
    pub filter: String,
    /// Agents on PATH and not on PATH, ignoring the filter.
    pub installed_count: usize,
    /// Agents not found on PATH, ignoring the filter.
    pub missing_count: usize,
    /// The same, for the agents that match the filter.
    pub installed_match_count: usize,
    /// Not-installed agents that match the filter.
    pub missing_match_count: usize,
}

/// Lowercase one character at a time, like zsh's `${(L)...}` (no final sigma, and
/// `İ` gives `i`).
fn lower(text: &str) -> String {
    text.chars()
        .map(|c| c.to_lowercase().next().unwrap_or(c))
        .collect()
}

impl Picker {
    /// Build the picker from the sorted definitions; `installed` gives the binary on
    /// PATH for one. The rows are built and the first agent selected.
    pub fn new(defs: Vec<AgentDef>, installed: impl Fn(&AgentDef) -> Option<String>) -> Self {
        let mut shortcuts = 1..=9u8;
        let agents: Vec<Agent> = defs
            .into_iter()
            .map(|def| {
                let binary = installed(&def);
                let shortcut = if binary.is_some() {
                    shortcuts.next()
                } else {
                    None
                };
                Agent {
                    def,
                    binary,
                    shortcut,
                }
            })
            .collect();
        let installed_count = agents.iter().filter(|a| a.binary.is_some()).count();
        let missing_count = agents.len() - installed_count;
        let mut picker = Picker {
            agents,
            view: Vec::new(),
            selected: None,
            // Nothing installed would leave nothing to select.
            show_missing: installed_count == 0,
            filtering: false,
            filter: String::new(),
            installed_count,
            missing_count,
            installed_match_count: 0,
            missing_match_count: 0,
        };
        picker.build_view();
        picker.select_first_listed();
        picker
    }

    /// The selected agent, if the filter leaves one.
    pub(crate) fn selected_agent(&self) -> Option<&Agent> {
        self.selected.and_then(|i| self.agents.get(i))
    }

    /// Select the agent called `name` when it is installed and listed.
    pub fn select_last_used(&mut self, name: &str) {
        let found = self
            .agents
            .iter()
            .position(|a| a.def.name == name && a.binary.is_some());
        if let Some(i) = found
            && self.view.contains(&Row::Agent(i))
        {
            self.selected = Some(i);
        }
    }

    /// The agent behind number key `n` (1 to 9).
    pub(crate) fn agent_for_shortcut(&self, n: u8) -> Option<usize> {
        self.agents.iter().position(|a| a.shortcut == Some(n))
    }

    /// A word in the name starts with the filter, ignoring case. A space or a hyphen
    /// starts a word.
    fn matches_filter(&self, agent: &Agent) -> bool {
        let name = format!(" {}", lower(&agent.def.name));
        let filter = lower(&self.filter);
        [" ", "-"]
            .iter()
            .any(|start| name.contains(&format!("{start}{filter}")))
    }

    /// Rebuild `view` from the agents that match the filter.
    pub(crate) fn build_view(&mut self) {
        let mut installed = Vec::new();
        let mut missing = Vec::new();
        for (i, agent) in self.agents.iter().enumerate() {
            if self.matches_filter(agent) {
                if agent.binary.is_some() {
                    installed.push(Row::Agent(i));
                } else {
                    missing.push(Row::Agent(i));
                }
            }
        }
        self.installed_match_count = installed.len();
        self.missing_match_count = missing.len();

        self.view.clear();
        if !installed.is_empty() {
            self.view.push(Row::Installed);
            self.view.append(&mut installed);
        }
        if !missing.is_empty() {
            self.view.push(Row::Missing);
            if self.show_missing || !self.filter.is_empty() {
                self.view.append(&mut missing);
            }
        }

        // Collapsing the group or filtering can hide the selected agent.
        let visible = self
            .selected
            .is_some_and(|s| self.view.contains(&Row::Agent(s)));
        if !visible {
            self.select_first_listed();
        }
    }

    /// Select the first agent in the view, or nothing when the filter matches none.
    pub(crate) fn select_first_listed(&mut self) {
        self.selected = self.view.iter().find_map(|row| match row {
            Row::Agent(i) => Some(*i),
            _ => None,
        });
    }

    /// Move the selection by `step` (1 or -1) over the headings.
    pub fn move_selection(&mut self, step: i32) {
        let Some(selected) = self.selected else {
            return;
        };
        let Some(at) = self.view.iter().position(|r| *r == Row::Agent(selected)) else {
            return;
        };
        let agent = |row: &Row| match row {
            Row::Agent(i) => Some(*i),
            _ => None,
        };
        let next = if step < 0 {
            self.view
                .get(..at)
                .and_then(|b| b.iter().rev().find_map(agent))
        } else {
            self.view
                .get(at + 1..)
                .and_then(|a| a.iter().find_map(agent))
        };
        if next.is_some() {
            self.selected = next;
        }
    }

    /// Show or hide the not installed group. Ignored when nothing is installed or
    /// nothing is missing.
    pub fn toggle_missing(&mut self) {
        if self.installed_count == 0 || self.missing_count == 0 {
            return;
        }
        self.show_missing = !self.show_missing;
        self.build_view();
    }

    /// Start filtering with an empty text.
    pub fn start_filter(&mut self) {
        self.filtering = true;
        self.filter.clear();
    }

    /// Add a character to the filter text and select the first match.
    pub fn append_to_filter(&mut self, c: char) {
        self.filter.push(c);
        self.build_view();
        self.select_first_listed();
    }

    /// Delete the last filter character, or stop filtering when there is none.
    pub fn delete_filter_character(&mut self) {
        if self.filter.pop().is_none() {
            self.stop_filter();
            return;
        }
        self.build_view();
        self.select_first_listed();
    }

    /// Stop filtering and show the full list again.
    pub fn stop_filter(&mut self) {
        self.filtering = false;
        self.filter.clear();
        self.build_view();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn def(name: &str) -> AgentDef {
        AgentDef {
            name: name.to_string(),
            candidates: vec![name.to_lowercase()],
            url: "u".to_string(),
            description: String::new(),
            hint: String::new(),
        }
    }

    /// Agents whose name is in `have` are installed.
    fn picker(names: &[&str], have: &[&str]) -> Picker {
        let defs = names.iter().map(|n| def(n)).collect();
        Picker::new(defs, |d| {
            have.contains(&d.name.as_str()).then(|| d.name.clone())
        })
    }

    fn code_picker() -> Picker {
        picker(
            &["Claude Code", "OpenCode", "Aider", "Gemini-CLI"],
            &["Claude Code", "OpenCode"],
        )
    }

    #[test]
    fn groups_installed_first_and_collapses_missing() {
        let p = code_picker();
        assert_eq!(
            p.view,
            vec![Row::Installed, Row::Agent(0), Row::Agent(1), Row::Missing]
        );
        assert_eq!((p.installed_count, p.missing_count), (2, 2));
        assert_eq!(p.selected, Some(0));
        assert!(!p.show_missing);
    }

    #[test]
    fn shortcuts_stop_at_nine() {
        let names: Vec<String> = (0..11).map(|i| format!("A{i}")).collect();
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        let p = picker(&refs, &refs);
        assert_eq!(p.agent_for_shortcut(1), Some(0));
        assert_eq!(p.agent_for_shortcut(9), Some(8));
        assert_eq!(p.agents[9].shortcut, None);
        assert_eq!(p.agent_for_shortcut(0), None);
    }

    #[test]
    fn shortcuts_skip_missing_agents() {
        let p = code_picker();
        assert_eq!(p.agent_for_shortcut(1), Some(0));
        assert_eq!(p.agent_for_shortcut(2), Some(1));
        assert_eq!(p.agent_for_shortcut(3), None);
    }

    #[test]
    fn nothing_installed_expands_missing() {
        let mut p = picker(&["A", "B"], &[]);
        assert!(p.show_missing);
        assert_eq!(p.view, vec![Row::Missing, Row::Agent(0), Row::Agent(1)]);
        assert_eq!(p.selected, Some(0));
        p.toggle_missing();
        assert!(p.show_missing);
    }

    #[test]
    fn filter_matches_word_starts() {
        let mut p = code_picker();
        p.start_filter();
        for c in "CODE".chars() {
            p.append_to_filter(c);
        }
        assert_eq!(p.view, vec![Row::Installed, Row::Agent(0)]);
        assert_eq!((p.installed_match_count, p.missing_match_count), (1, 0));

        p.stop_filter();
        for c in "cli".chars() {
            p.append_to_filter(c);
        }
        // The hyphen starts a word; a filter shows the missing group expanded.
        assert_eq!(p.view, vec![Row::Missing, Row::Agent(3)]);
        assert_eq!(p.selected, Some(3));
    }

    #[test]
    fn filter_with_a_space_and_no_match() {
        let mut p = code_picker();
        for c in "claude c".chars() {
            p.append_to_filter(c);
        }
        assert_eq!(p.view, vec![Row::Installed, Row::Agent(0)]);
        p.append_to_filter('z');
        assert!(p.view.is_empty());
        assert_eq!(p.selected, None);
    }

    #[test]
    fn empty_filter_matches_everything() {
        let mut p = code_picker();
        p.toggle_missing();
        assert_eq!(p.view.len(), 6);
    }

    #[test]
    fn non_ascii_letters_lowercase() {
        let mut p = picker(&["Éclair"], &["Éclair"]);
        p.append_to_filter('é');
        assert_eq!(p.selected, Some(0));
    }

    #[test]
    fn selection_falls_back_when_hidden() {
        let mut p = code_picker();
        p.toggle_missing();
        p.selected = Some(3);
        p.toggle_missing();
        assert_eq!(p.selected, Some(0));
    }

    #[test]
    fn moving_skips_headings() {
        let mut p = code_picker();
        p.toggle_missing();
        // Installed, 0, 1, Missing, 2, 3
        p.move_selection(1);
        assert_eq!(p.selected, Some(1));
        p.move_selection(1);
        assert_eq!(p.selected, Some(2));
        p.move_selection(1);
        p.move_selection(1);
        assert_eq!(p.selected, Some(3));
        p.move_selection(-1);
        p.move_selection(-1);
        p.move_selection(-1);
        p.move_selection(-1);
        assert_eq!(p.selected, Some(0));
    }

    #[test]
    fn moving_with_nothing_selected_does_nothing() {
        let mut p = code_picker();
        p.selected = None;
        p.move_selection(1);
        assert_eq!(p.selected, None);
    }

    #[test]
    fn toggling_shows_and_hides_missing() {
        let mut p = code_picker();
        p.toggle_missing();
        assert_eq!(p.view.len(), 6);
        p.toggle_missing();
        assert_eq!(p.view.len(), 4);
        let mut all = picker(&["A"], &["A"]);
        all.toggle_missing();
        assert!(!all.show_missing);
    }

    #[test]
    fn last_used_selects_only_when_installed_and_listed() {
        let mut p = code_picker();
        p.select_last_used("OpenCode");
        assert_eq!(p.selected, Some(1));
        p.select_last_used("Aider");
        assert_eq!(p.selected, Some(1));
        p.select_last_used("nobody");
        assert_eq!(p.selected, Some(1));
    }

    #[test]
    fn filter_editing() {
        let mut p = code_picker();
        p.start_filter();
        assert!(p.filtering);
        p.append_to_filter('o');
        p.append_to_filter('p');
        assert_eq!(p.selected, Some(1));
        p.delete_filter_character();
        assert_eq!(p.filter, "o");
        assert_eq!(p.selected, Some(1));
        p.delete_filter_character();
        assert!(p.filter.is_empty() && p.filtering);
        assert_eq!(p.selected, Some(0));
        p.delete_filter_character();
        assert!(!p.filtering);
        p.append_to_filter('a');
        p.stop_filter();
        assert!(!p.filtering && p.filter.is_empty());
        assert_eq!(p.view.len(), 4);
    }
}
