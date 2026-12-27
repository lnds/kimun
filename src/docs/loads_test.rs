use super::*;
use crate::config::KimunConfig;

fn guide(path: &str, text: &str) -> Guide {
    Guide {
        path: path.into(),
        walked: path.into(),
        page: Some(Page {
            source: path.into(),
            text: text.to_string(),
            tokens: context::tokens(text),
        }),
    }
}

fn unread(path: &str) -> Guide {
    Guide {
        page: None,
        ..guide(path, "")
    }
}

fn loads_with(toml: &str, guides: &[Guide], base: &str) -> Vec<Load> {
    let config: KimunConfig = toml::from_str(toml).unwrap();
    loads(guides, &Agents::new(&config.docs.agents), Path::new(base))
}

fn limit(bytes: usize) -> String {
    format!("[docs.agents.agents]\nmax_bytes = {bytes}\n")
}

/// The files left out, with their reason and the bytes loaded.
fn left_out(load: &Load) -> Vec<(usize, Reason, usize)> {
    load.left_out
        .iter()
        .map(|l| (l.file, l.reason, l.loaded_bytes))
        .collect()
}

#[test]
fn a_load_is_the_instructions_from_the_root_down() {
    let guides = [
        guide("CLAUDE.md", &"a".repeat(400)),
        guide("apps/web/CLAUDE.md", &"a".repeat(200)),
        guide("apps/web/AGENTS.md", &"a".repeat(80)),
        guide("apps/api/CLAUDE.md", &"a".repeat(40)),
    ];
    let found = loads_with("", &guides, "");
    let summary: Vec<(&str, &str, Vec<usize>, usize)> = found
        .iter()
        .map(|l| {
            assert_eq!(l.tokens, l.loaded_tokens);
            let dir = l.dir.to_str().unwrap();
            (dir, l.agent.as_str(), l.files.clone(), l.tokens)
        })
        .collect();
    assert_eq!(
        summary,
        [
            ("apps/web", "claude", vec![0, 1], 150),
            ("apps/api", "claude", vec![0, 3], 110),
            ("", "claude", vec![0], 100),
            ("apps/web", "agents", vec![2], 20),
        ]
    );
}

#[test]
fn an_override_wins_and_the_budget_cuts_the_guide_below() {
    // The example of issue 339.
    let guides = [
        guide("AGENTS.md", "root\n"),
        guide("AGENTS.override.md", "root local guide\n"),
        guide("lib/AGENTS.md", "module\n"),
    ];
    let found = loads_with(&limit(20), &guides, "lib/pkg");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].dir, Path::new(""));
    assert_eq!(found[0].files, [1, 2]);
    assert_eq!((found[0].tokens, found[0].loaded_tokens), (7, 6));
    assert_eq!(
        left_out(&found[0]),
        [(0, Reason::Shadowed, 0), (2, Reason::Truncated, 3)]
    );
    let whole = loads_with(&limit(24), &guides, "lib/pkg");
    assert_eq!(left_out(&whole[0]), [(0, Reason::Shadowed, 0)]);
    let spent = loads_with(&limit(17), &guides, "lib/pkg");
    assert_eq!(left_out(&spent[0])[1], (2, Reason::OverBudget, 0));
    assert_eq!(spent[0].tokens, 7);
}

#[test]
fn all_the_files_of_a_directory_are_read_in_the_order_listed() {
    let guides = [
        guide(".claude/CLAUDE.md", "b"),
        guide("CLAUDE.local.md", "c"),
        guide("CLAUDE.md", "a"),
    ];
    let found = loads_with("", &guides, "");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].files, [2, 0, 1]);
    assert!(found[0].left_out.is_empty());
}

#[test]
fn a_blank_override_wins_without_spending_the_budget() {
    let guides = [
        guide("AGENTS.md", "root"),
        guide("AGENTS.override.md", " \n "),
        guide("api/AGENTS.md", "module"),
    ];
    let found = loads_with(&limit(6), &guides, "api");
    assert_eq!(left_out(&found[0]), [(0, Reason::Shadowed, 0)]);
    assert_eq!(found[0].loaded_tokens, 2);
}

#[test]
fn a_blank_start_is_cut_and_leaves_its_bytes_to_the_next() {
    let guides = [
        guide("AGENTS.md", "    rules"),
        guide("api/AGENTS.md", "module"),
    ];
    let found = loads_with(&limit(4), &guides, "api");
    assert_eq!(
        left_out(&found[0]),
        [(0, Reason::Truncated, 0), (1, Reason::Truncated, 4)]
    );
    assert_eq!(found[0].loaded_tokens, 1);
}

#[test]
fn the_budget_may_end_inside_a_character() {
    let found = loads_with(&limit(3), &[guide("AGENTS.md", "abé")], "");
    assert_eq!(left_out(&found[0]), [(0, Reason::Truncated, 3)]);
    assert_eq!(found[0].loaded_tokens, 1);
}

#[test]
fn an_unread_override_still_wins() {
    let guides = [guide("AGENTS.md", "root"), unread("AGENTS.override.md")];
    let found = loads_with("", &guides, "");
    assert!(found[0].files.is_empty());
    assert_eq!(left_out(&found[0]), [(0, Reason::Shadowed, 0)]);
}

#[test]
fn only_the_analysed_directory_and_those_under_it_have_loads() {
    let guides = [
        guide("CLAUDE.md", "root"),
        guide("pkg/api/CLAUDE.md", "api"),
        guide("pkg/api/v1/CLAUDE.md", "v1"),
        guide("pkg/web/CLAUDE.md", "web"),
    ];
    let found = loads_with("", &guides, "pkg/api");
    let dirs: Vec<_> = found.iter().map(|l| l.dir.to_str().unwrap()).collect();
    assert_eq!(dirs, ["v1", ""]);
    assert_eq!(found[0].files, [0, 1, 2]);
    assert!(loads_with("", &[unread("CLAUDE.md")], "pkg").is_empty());
}
