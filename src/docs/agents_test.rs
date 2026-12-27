use super::*;
use crate::config::KimunConfig;

fn agents(toml: &str) -> Agents {
    let config: KimunConfig = toml::from_str(toml).unwrap();
    Agents::new(&config.docs.agents)
}

fn agent<'a>(agents: &'a Agents, name: &str) -> &'a Agent {
    agents.iter().find(|a| a.name == name).unwrap()
}

#[test]
fn the_built_in_agents_read_their_files() {
    let known = agents("");
    let names: Vec<&str> = known.iter().map(|a| a.name.as_str()).collect();
    assert_eq!(names, ["agents", "claude", "gemini"]);
    let codex = agent(&known, "agents");
    assert_eq!(codex.select, Select::First);
    assert_eq!(codex.max_bytes, Some(32768));
    for path in [
        "CLAUDE.md",
        "a/CLAUDE.local.md",
        "AGENTS.override.md",
        "a/b/GEMINI.md",
    ] {
        assert!(known.read(Path::new(path)), "{path}");
    }
    assert!(!known.read(Path::new("README.md")));
    assert!(!known.read(Path::new("MY-AGENTS.md")));
}

#[test]
fn a_file_counts_for_the_directory_its_longest_name_leaves() {
    let known = agents("");
    let claude = agent(&known, "claude");
    let place = |path| claude.place(Path::new(path));
    assert_eq!(place("web/CLAUDE.md"), Some((Path::new("web"), 0)));
    assert_eq!(place("web/.claude/CLAUDE.md"), Some((Path::new("web"), 1)));
    assert_eq!(place(".claude/CLAUDE.md"), Some((Path::new(""), 1)));
    assert_eq!(place("AGENTS.md"), None);
}

#[test]
fn a_key_replaces_that_key_alone() {
    let known = agents("[docs.agents.agents]\nmax_bytes = 20\n");
    let codex = agent(&known, "agents");
    assert_eq!(codex.max_bytes, Some(20));
    assert_eq!(codex.select, Select::First);
    assert!(codex.place(Path::new("AGENTS.override.md")).is_some());
    let known = agents("[docs.agents.agents]\nfiles = [\"AGENTS.md\"]\nselect = \"all\"\n");
    let codex = agent(&known, "agents");
    assert_eq!(codex.select, Select::All);
    assert_eq!(codex.max_bytes, Some(32768));
    assert!(codex.place(Path::new("AGENTS.override.md")).is_none());
}

#[test]
fn a_new_name_adds_an_agent_and_no_files_turn_one_off() {
    let known = agents(
        "[docs.agents.aider]\nfiles = [\"./CONVENTIONS.md\"]\n[docs.agents.gemini]\nfiles = []\n",
    );
    assert!(known.read(Path::new("CONVENTIONS.md")));
    assert_eq!(agent(&known, "aider").select, Select::All);
    assert_eq!(agent(&known, "aider").max_bytes, None);
    assert!(!known.read(Path::new("GEMINI.md")));
}

#[test]
fn a_name_that_leads_out_of_the_directory_reads_nothing() {
    let known = agents("[docs.agents.x]\nfiles = [\"\", \".\", \"../UP.md\", \"/etc/ROOT.md\"]\n");
    for path in ["UP.md", "etc/ROOT.md", "any.md"] {
        assert!(!known.read(Path::new(path)), "{path}");
    }
}
