//! Named groups of windows for Alt+Tab. Rules select windows by app and by text in their title.
use serde::{Deserialize, Serialize};

/// A way of recognising a window.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rule {
    /// An app id or exe name; empty matches any app when `title` is set.
    pub app: String,
    /// Text that the window title must contain; empty matches any title.
    pub title: String,
}

/// A named group of rules.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Group {
    pub name: String,
    pub rules: Vec<Rule>,
}

/// A window as Alt+Tab sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Window<'a> {
    pub id: isize,
    pub app: &'a str,
    pub title: &'a str,
}

/// A section of the Alt+Tab list. `None` holds windows that belong to no group.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Section {
    pub name: Option<String>,
    pub windows: Vec<isize>,
}

fn same_ignore_case(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

fn contains_ignore_case(haystack: &str, needle: &str) -> bool {
    haystack.to_lowercase().contains(&needle.to_lowercase())
}

fn same_rule(a: &Rule, b: &Rule) -> bool {
    same_ignore_case(&a.app, &b.app) && same_ignore_case(&a.title, &b.title)
}

/// The group a window belongs to. Title rules win over app-only rules; ties go to the first group.
fn group_of(window: &Window, groups: &[Group]) -> Option<usize> {
    let mut app_only = None;
    for (i, group) in groups.iter().enumerate() {
        for rule in &group.rules {
            if rule.app.is_empty() && rule.title.is_empty() {
                continue;
            }
            if !rule.app.is_empty() && !same_ignore_case(&rule.app, window.app) {
                continue;
            }
            if rule.title.is_empty() {
                if app_only.is_none() {
                    app_only = Some(i);
                }
            } else if contains_ignore_case(window.title, &rule.title) {
                return Some(i);
            }
        }
    }
    app_only
}

/// The windows in sections, in group order with ungrouped windows last, keeping recent-use order within each.
pub fn arrange(windows: &[Window], groups: &[Group]) -> Vec<Section> {
    let mut buckets = vec![Vec::new(); groups.len()];
    let mut ungrouped = Vec::new();
    for window in windows {
        match group_of(window, groups) {
            Some(i) => buckets[i].push(window.id),
            None => ungrouped.push(window.id),
        }
    }
    let mut sections: Vec<_> = groups.iter().zip(buckets).filter(|(_, ids)| !ids.is_empty()).map(|(group, windows)| Section { name: Some(group.name.clone()), windows }).collect();
    if !ungrouped.is_empty() {
        sections.push(Section { name: None, windows: ungrouped });
    }
    sections
}

/// Puts a rule in the named group, creating it at the end if needed, and removes it from any other group.
pub fn assign(groups: &mut Vec<Group>, name: &str, rule: Rule) {
    let rule = Rule { app: rule.app.trim().to_string(), title: rule.title.trim().to_string() };
    if rule.app.is_empty() && rule.title.is_empty() {
        return;
    }
    let name = name.trim();
    if name.is_empty() {
        for group in groups.iter_mut() {
            group.rules.retain(|r| !same_rule(r, &rule));
        }
        return;
    }
    let key = name.to_lowercase();
    match groups.iter().position(|g| g.name.trim().to_lowercase() == key) {
        Some(target) => {
            for (i, group) in groups.iter_mut().enumerate() {
                if i != target {
                    group.rules.retain(|r| !same_rule(r, &rule));
                }
            }
            if !groups[target].rules.iter().any(|r| same_rule(r, &rule)) {
                groups[target].rules.push(rule);
            }
        }
        None => {
            for group in groups.iter_mut() {
                group.rules.retain(|r| !same_rule(r, &rule));
            }
            groups.push(Group { name: name.to_string(), rules: vec![rule] });
        }
    }
}

/// Trims fields, drops unnamed groups, merges groups by name ignoring case, and drops empty or repeated rules.
pub fn tidy(groups: Vec<Group>) -> Vec<Group> {
    let mut out: Vec<Group> = Vec::new();
    for group in groups {
        let name = group.name.trim().to_string();
        if name.is_empty() {
            continue;
        }
        let at = match out.iter().position(|g| same_ignore_case(&g.name, &name)) {
            Some(i) => i,
            None => {
                out.push(Group { name, rules: Vec::new() });
                out.len() - 1
            }
        };
        for rule in group.rules {
            let rule = Rule { app: rule.app.trim().to_string(), title: rule.title.trim().to_string() };
            if (rule.app.is_empty() && rule.title.is_empty()) || out[at].rules.iter().any(|r| same_rule(r, &rule)) {
                continue;
            }
            out[at].rules.push(rule);
        }
    }
    out
}

/// The first window of the next or previous section, wrapping around.
pub fn next_section(sections: &[Section], selected: isize, back: bool) -> Option<isize> {
    if sections.is_empty() {
        return None;
    }
    let Some(at) = sections.iter().position(|s| s.windows.contains(&selected)) else {
        return sections.iter().find_map(|s| s.windows.first().copied());
    };
    if sections.len() == 1 {
        return sections[0].windows.first().copied();
    }
    let step = if back { sections.len() - 1 } else { 1 };
    for k in 1..sections.len() {
        if let Some(id) = sections[(at + k * step) % sections.len()].windows.first() {
            return Some(*id);
        }
    }
    sections[at].windows.first().copied()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn rule(app: &str, title: &str) -> Rule {
        Rule { app: app.into(), title: title.into() }
    }

    fn group(name: &str, rules: Vec<Rule>) -> Group {
        Group { name: name.into(), rules }
    }

    fn window<'a>(id: isize, app: &'a str, title: &'a str) -> Window<'a> {
        Window { id, app, title }
    }

    fn section(name: Option<&str>, windows: &[isize]) -> Section {
        Section { name: name.map(String::from), windows: windows.to_vec() }
    }

    #[test]
    fn groups_and_ungrouped_keep_recent_order() {
        let groups = vec![group("Development", vec![rule("code.exe", ""), rule("wt.exe", "")]), group("Chat", vec![rule("discord.exe", ""), rule("whatsapp.exe", "")])];
        let windows = vec![
            window(1, "code.exe", "main.rs"),
            window(2, "whatsapp.exe", "WhatsApp"),
            window(3, "notepad.exe", "notes.txt"),
            window(4, "code.exe", "lib.rs"),
            window(5, "wt.exe", "PowerShell"),
            window(6, "chrome.exe", "News"),
        ];
        assert_eq!(arrange(&windows, &groups), vec![section(Some("Development"), &[1, 4, 5]), section(Some("Chat"), &[2]), section(None, &[3, 6]),]);
    }

    #[test]
    fn whatsapp_web_goes_to_chat_though_web_comes_first() {
        let groups = vec![group("Web", vec![rule("brave.exe", "")]), group("Chat", vec![rule("brave.exe", "WhatsApp")])];
        let windows = vec![window(1, "brave.exe", "WhatsApp Web - Brave"), window(2, "brave.exe", "Rust news - Brave"), window(3, "discord.exe", "Discord")];
        assert_eq!(arrange(&windows, &groups), vec![section(Some("Web"), &[2]), section(Some("Chat"), &[1]), section(None, &[3])]);
    }

    #[test]
    fn equally_specific_rules_go_to_the_first_group() {
        let groups = vec![group("First", vec![rule("chrome.exe", "Docs"), rule("slack.exe", "")]), group("Second", vec![rule("chrome.exe", "Docs"), rule("slack.exe", "")])];
        let windows = vec![window(1, "chrome.exe", "Docs - Google Chrome"), window(2, "slack.exe", "Slack")];
        assert_eq!(arrange(&windows, &groups), vec![section(Some("First"), &[1, 2])]);
    }

    #[test]
    fn matching_ignores_case_and_handles_accents_and_korean() {
        let groups = vec![group("Équipe", vec![rule("DISCORD.EXE", "Café")]), group("채팅", vec![rule("", "채팅")]), group("docs", vec![rule("notepad.exe", "RÉSUMÉ")])];
        let windows = vec![window(1, "discord.exe", "Bienvenue au CAFÉ"), window(2, "some.exe", "채팅 - 친구"), window(3, "notepad.exe", "Mon résumé"), window(4, "discord.exe", "General")];
        assert_eq!(arrange(&windows, &groups), vec![section(Some("Équipe"), &[1]), section(Some("채팅"), &[2]), section(Some("docs"), &[3]), section(None, &[4])]);
    }

    #[test]
    fn empty_rules_groups_and_windows() {
        assert_eq!(arrange(&[], &[]), vec![]);
        let windows = vec![window(1, "notepad.exe", "notes"), window(2, "other.exe", "notes"), window(3, "notepad.exe", "other")];
        assert_eq!(arrange(&windows, &[]), vec![section(None, &[1, 2, 3])]);
        let groups = vec![group("Empty", vec![rule("", "")]), group("AnyTitle", vec![rule("notepad.exe", "")]), group("ByTitle", vec![rule("", "notes")])];
        assert_eq!(arrange(&windows, &groups), vec![section(Some("AnyTitle"), &[3]), section(Some("ByTitle"), &[1, 2])]);
        let empty_group = vec![group("Nothing", vec![])];
        assert_eq!(arrange(&windows, &empty_group), vec![section(None, &[1, 2, 3])]);
        assert_eq!(arrange(&[], &groups), vec![]);
    }

    #[test]
    fn every_window_appears_exactly_once() {
        let groups = vec![
            group("Chat", vec![rule("discord.exe", ""), rule("brave.exe", "WhatsApp")]),
            group("Development", vec![rule("code.exe", ""), rule("wt.exe", ""), rule("", "pull request")]),
            group("Empty", vec![rule("", "")]),
        ];
        let windows: Vec<_> = (0..40)
            .map(|i| {
                let (app, title) = match i % 8 {
                    0 => ("discord.exe", "Discord"),
                    1 => ("brave.exe", "WhatsApp Web"),
                    2 => ("brave.exe", "News"),
                    3 => ("code.exe", "main.rs"),
                    4 => ("wt.exe", "Terminal"),
                    5 => ("brave.exe", "My pull request"),
                    6 => ("notepad.exe", "notes"),
                    _ => ("other.exe", "something"),
                };
                Window { id: i, app, title }
            })
            .collect();
        let sections = arrange(&windows, &groups);
        let got: Vec<isize> = sections.iter().flat_map(|s| s.windows.iter().copied()).collect();
        let expected: Vec<isize> = windows.iter().map(|w| w.id).collect();
        assert_eq!(got.len(), expected.len());
        assert_eq!(got.iter().copied().collect::<HashSet<_>>(), expected.iter().copied().collect::<HashSet<_>>());
        assert!(sections.iter().all(|s| !s.windows.is_empty()));
        for section in &sections {
            let positions: Vec<usize> = section.windows.iter().map(|id| *id as usize).collect();
            assert!(positions.windows(2).all(|pair| pair[0] < pair[1]));
        }
    }

    #[test]
    fn assigning_rules_to_groups() {
        let mut groups = vec![];
        let discord = rule("discord.exe", "");
        let whatsapp = rule("whatsapp.exe", "");
        assign(&mut groups, "Chat", discord.clone());
        assert_eq!(groups, vec![group("Chat", vec![discord.clone()])]);

        assign(&mut groups, "chat", whatsapp.clone());
        assert_eq!(groups, vec![group("Chat", vec![discord.clone(), whatsapp.clone()])]);

        assign(&mut groups, "CHAT", whatsapp.clone());
        assert_eq!(groups, vec![group("Chat", vec![discord.clone(), whatsapp.clone()])]);

        let code = rule("code.exe", "");
        assign(&mut groups, "Development", code.clone());
        assign(&mut groups, "development", discord.clone());
        assert_eq!(groups, vec![group("Chat", vec![whatsapp.clone()]), group("Development", vec![code.clone(), discord])]);

        assign(&mut groups, "   ", whatsapp.clone());
        assert_eq!(groups[0], group("Chat", vec![]));
        assert_eq!(groups[1], group("Development", vec![code.clone(), rule("discord.exe", "")]));

        let before = groups.clone();
        assign(&mut groups, "Ignored", Rule::default());
        assert_eq!(groups, before);
    }

    #[test]
    fn assigning_trims_rules_and_ignores_blank_ones() {
        let mut groups = vec![group("Chat", vec![rule("discord.exe", "")])];
        let before = groups.clone();
        for name in ["Chat", "New", ""] {
            assign(&mut groups, name, rule("  ", " \t "));
            assert_eq!(groups, before);
        }
        assign(&mut groups, "Chat", rule(" Discord.exe ", " "));
        assert_eq!(groups, before, "the same rule with spaces is not another one");
        assign(&mut groups, "Web", rule(" brave.exe ", " Rust news "));
        assert_eq!(groups[1], group("Web", vec![rule("brave.exe", "Rust news")]));
        assign(&mut groups, " ", rule(" discord.exe", "  "));
        assert_eq!(groups[0].rules, vec![]);
    }

    #[test]
    fn tidying_groups_and_rules() {
        let groups = vec![
            group(" Chat ", vec![rule(" Discord.exe ", " "), rule(" Discord.exe ", ""), rule("  ", "  "), rule("", " WhatsApp ")]),
            group("   ", vec![rule("x.exe", "")]),
            group("chat", vec![rule("discord.exe", ""), rule("whatsapp.exe", ""), rule("", "WhatsApp")]),
            group("Équipe", vec![rule("code.exe", "")]),
            group("équipe", vec![rule("wt.exe", "")]),
            group("Development", vec![]),
        ];
        assert_eq!(
            tidy(groups),
            vec![
                group("Chat", vec![rule("Discord.exe", ""), rule("", "WhatsApp"), rule("whatsapp.exe", "")]),
                group("Équipe", vec![rule("code.exe", ""), rule("wt.exe", "")]),
                group("Development", vec![]),
            ]
        );
    }

    #[test]
    fn moving_between_sections() {
        let sections = vec![section(Some("Chat"), &[10, 11]), section(Some("Development"), &[20]), section(None, &[30, 31])];
        assert_eq!(next_section(&sections, 10, false), Some(20));
        assert_eq!(next_section(&sections, 20, false), Some(30));
        assert_eq!(next_section(&sections, 30, false), Some(10));
        assert_eq!(next_section(&sections, 20, true), Some(10));
        assert_eq!(next_section(&sections, 10, true), Some(30));
        assert_eq!(next_section(&sections, 30, true), Some(20));
        assert_eq!(next_section(&sections, 999, false), Some(10));
        assert_eq!(next_section(&sections, 999, true), Some(10));

        let one = vec![section(Some("Chat"), &[5, 6])];
        assert_eq!(next_section(&one, 6, false), Some(5));
        assert_eq!(next_section(&one, 5, true), Some(5));
        assert_eq!(next_section(&one, 999, false), Some(5));
        assert_eq!(next_section(&[], 5, false), None);
        assert_eq!(next_section(&[], 5, true), None);
    }

    #[test]
    fn missing_fields_load_as_empty() {
        let groups: Vec<Group> = serde_json::from_str(r#"[{"name":"Chat","rules":[{"app":"discord.exe"}]},{"name":"NoRules"},{}]"#).unwrap();
        assert_eq!(
            groups,
            vec![Group { name: "Chat".into(), rules: vec![Rule { app: "discord.exe".into(), title: String::new() }] }, Group { name: "NoRules".into(), rules: vec![] }, Group::default(),]
        );
        assert_eq!(serde_json::from_str::<Rule>(r#"{"title":"docs"}"#).unwrap(), Rule { app: String::new(), title: "docs".into() });
        assert_eq!(serde_json::from_str::<Group>("{}").unwrap(), Group::default());
    }
}
