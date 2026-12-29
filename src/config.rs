/// Project-level configuration loaded from `.kimun.toml`.
///
/// Searched in order: git repository root, then current directory.
/// Missing file or parse errors are silently ignored — defaults apply.
///
/// Example `.kimun.toml`:
/// ```toml
/// [smells]
/// max_lines  = 30   # flag long functions at >30 body lines (default: 50)
/// max_params = 3    # flag functions with >3 parameters     (default: 4)
///
/// [dups]
/// min_lines      = 6    # minimum block size for duplication (default: 6)
/// max_duplicates = 10   # CI gate: fail if duplicate groups exceed N
/// max_dup_ratio  = 5.0  # CI gate: fail if duplicated-lines % exceeds this
///
/// [score]
/// model      = "cogcom"  # scoring model: cogcom, cogcom-0.35 or legacy (default: cogcom)
/// fail_below = "B-"      # CI gate: fail if score is below this grade
///
/// [age]
/// active_days = 90    # days threshold for Active status  (default: 90)
/// frozen_days = 365   # days threshold for Frozen status  (default: 365)
///
/// [tc]
/// min_degree   = 3    # minimum commits per file to include (default: 3)
/// min_strength = 0.3  # minimum coupling strength to show
///
/// [hotspots]
/// complexity = "indent"  # complexity metric: indent, cycom, cogcom (default: indent)
///
/// [map]
/// llm_friendly = 95  # km map --color-by llm: from this score a file is LLM-friendly (default: 95)
/// llm_risk     = 70  # below this score it is an LLM risk (default: 70)
///
/// [impact]
/// inert = ["scripts/**"]  # changed files that reach nothing, besides documentation
/// entry_points = ["**/endpoint.ex"]  # files run rather than used, besides tasks and scripts
///
/// [docs.agents.agents]  # what a coding agent reads, for km docs context
/// files     = ["AGENTS.override.md", "AGENTS.md"]
/// select    = "first"  # the first one present in a directory, or "all" (default)
/// max_bytes = 32768    # shared from the repository root down
///
/// [exclude]
/// dirs       = ["vendor", "third_party"]  # directory names, at any depth (as --exclude-dir)
/// extensions = ["sql", "proto"]          # file extensions (as --exclude-ext)
/// patterns   = ["legacy/**", "*.min.js"] # globs from the analysis root (as --exclude)
///
/// [walk]
/// submodules = true  # read submodules, at a ref as in the working tree (default: false)
/// gitignore = true  # false: read what .gitignore leaves out, at a ref as in the working tree (default: true)
///
/// [blame]
/// copies = false  # do not follow lines copied between files, as --no-copies (default: true)
/// ```
use serde::Deserialize;

#[derive(Debug, Default, Deserialize)]
pub struct KimunConfig {
    #[serde(default)]
    pub smells: SmellsConfig,
    #[serde(default)]
    pub dups: DupsConfig,
    #[serde(default)]
    pub score: ScoreConfig,
    #[serde(default)]
    pub age: AgeConfig,
    #[serde(default)]
    pub tc: TcConfig,
    #[serde(default)]
    pub hotspots: HotspotsConfig,
    #[serde(default)]
    pub impact: ImpactConfig,
    #[serde(default)]
    pub map: MapConfig,
    #[serde(default)]
    pub exclude: ExcludeConfig,
    #[serde(default)]
    pub kinds: KindsConfig,
    #[serde(default)]
    pub docs: DocsConfig,
    #[serde(default)]
    pub walk: WalkSettings,
    #[serde(default)]
    pub blame: BlameConfig,
}

/// How `git blame` is read by `km knowledge`, `km authors`,
/// `km loc --by-author` and `km map --color-by knowledge`.
#[derive(Debug, Default, Deserialize)]
pub struct BlameConfig {
    /// Follow the lines moved or copied from the other files a commit
    /// changed (`git blame -C`). True when not given.
    pub copies: Option<bool>,
}

impl BlameConfig {
    /// Whether blame follows copied lines: unless `--no-copies` is given or
    /// the key is false.
    pub fn follows_copies(&self, no_copies: bool) -> bool {
        !no_copies && self.copies.unwrap_or(true)
    }
}

/// What the walk of every command goes into: submodules, and other
/// repositories nested in the tree, only when `submodules` is true.
#[derive(Debug, Deserialize)]
pub struct WalkSettings {
    /// Read submodules, at a ref as in the working tree, as `--submodules` does.
    #[serde(default)]
    pub submodules: bool,
    /// Honor `.gitignore`, `.git/info/exclude` and the global excludes file,
    /// at a ref as in the working tree; false reads what they match, as
    /// `--no-gitignore` does.
    #[serde(default = "WalkSettings::default_gitignore")]
    pub gitignore: bool,
}

impl Default for WalkSettings {
    fn default() -> Self {
        Self {
            submodules: false,
            gitignore: true,
        }
    }
}

impl WalkSettings {
    fn default_gitignore() -> bool {
        true
    }

    /// Whether `.gitignore` is honored: unless `--no-gitignore` is given or the key is false.
    pub fn honors_gitignore(&self, no_flag: bool) -> bool {
        self.gitignore && !no_flag
    }

    /// Whether submodules are read: when `--submodules` is given or the key is true.
    pub fn reads_submodules(&self, flag: bool) -> bool {
        flag || self.submodules
    }
}

/// Which documents describe which code, for the documentation block of
/// `km impact`.
#[derive(Debug, Default, Deserialize)]
pub struct DocsConfig {
    /// Globs of code, relative to the repository, and the documents that
    /// describe them: `"apps/payments/**" = "kb/payments/**"`.
    #[serde(default)]
    pub covers: std::collections::BTreeMap<String, OneOrMany>,
    /// Globs of documents that never need to follow the code.
    #[serde(default)]
    pub ignore: Vec<String>,
    /// What each coding agent reads, for `km docs context`, by its name.
    #[serde(default)]
    pub agents: std::collections::BTreeMap<String, AgentConfig>,
}

/// What a coding agent reads. A key not given keeps the built-in value of
/// that agent, if it has one.
#[derive(Debug, Default, Deserialize)]
pub struct AgentConfig {
    /// Names, or paths under each directory. None turns the agent off.
    pub files: Option<Vec<String>>,
    /// Which of the files a directory holds are read. All when not given.
    pub select: Option<Select>,
    /// Bytes shared by the files of a load, from the root down.
    pub max_bytes: Option<usize>,
}

/// Which of the files of an agent present in a directory it reads.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Select {
    /// The first present, in the order they are listed.
    First,
    All,
}

/// A value of `.kimun.toml` given as one string or as a list of them.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub enum OneOrMany {
    One(String),
    Many(Vec<String>),
}

impl OneOrMany {
    pub fn as_slice(&self) -> &[String] {
        match self {
            OneOrMany::One(value) => std::slice::from_ref(value),
            OneOrMany::Many(values) => values,
        }
    }
}

/// What kind each file is, besides what its language and path say, and
/// whether infrastructure is measured apart from code by default.
#[derive(Debug, Default, Deserialize)]
pub struct KindsConfig {
    /// Infrastructure written in a language of code (Terraform,
    /// Dockerfiles) is no longer measured as code unless `--kind` asks.
    #[serde(default)]
    pub separate: bool,
    /// Globs against the path relative to the analysis root.
    #[serde(default)]
    pub code: Vec<String>,
    #[serde(default)]
    pub docs: Vec<String>,
    #[serde(default)]
    pub infra: Vec<String>,
    #[serde(default)]
    pub data: Vec<String>,
}

/// Files and directories every command leaves out, added to the
/// `--exclude-dir`, `--exclude-ext` and `--exclude` flags.
#[derive(Debug, Default, Deserialize)]
pub struct ExcludeConfig {
    /// Directory names, matched at any depth, as `--exclude-dir`.
    #[serde(default)]
    pub dirs: Vec<String>,
    /// File extensions, case-insensitive, as `--exclude-ext`.
    #[serde(default)]
    pub extensions: Vec<String>,
    /// Globs against the path relative to the analysis root, as `--exclude`.
    #[serde(default)]
    pub patterns: Vec<String>,
}

/// Threshold overrides for `km smells`.
#[derive(Debug, Default, Deserialize)]
pub struct SmellsConfig {
    /// Maximum function body lines before flagging. CLI `--max-lines` takes precedence.
    pub max_lines: Option<usize>,
    /// Maximum parameter count before flagging. CLI `--max-params` takes precedence.
    pub max_params: Option<usize>,
}

impl SmellsConfig {
    pub const DEFAULT_MAX_LINES: usize = 50;
    pub const DEFAULT_MAX_PARAMS: usize = 4;

    /// Resolve final threshold: CLI flag > config file > hardcoded default.
    pub fn resolve_max_lines(&self, cli: Option<usize>) -> usize {
        cli.or(self.max_lines).unwrap_or(Self::DEFAULT_MAX_LINES)
    }

    pub fn resolve_max_params(&self, cli: Option<usize>) -> usize {
        cli.or(self.max_params).unwrap_or(Self::DEFAULT_MAX_PARAMS)
    }
}

/// Threshold overrides for `km dups` (also used by `km report` and `km score`).
#[derive(Debug, Default, Deserialize)]
pub struct DupsConfig {
    /// Minimum block size for a duplicate to count. CLI `--min-lines` takes precedence.
    pub min_lines: Option<usize>,
    /// CI gate: fail if duplicate groups exceed N. CLI `--max-duplicates` takes precedence.
    pub max_duplicates: Option<usize>,
    /// CI gate: fail if duplicated-lines ratio exceeds this %. CLI `--max-dup-ratio` takes precedence.
    pub max_dup_ratio: Option<f64>,
}

impl DupsConfig {
    pub const DEFAULT_MIN_LINES: usize = 6;

    pub fn resolve_min_lines(&self, cli: Option<usize>) -> usize {
        cli.or(self.min_lines).unwrap_or(Self::DEFAULT_MIN_LINES)
    }

    /// For optional gates: CLI value wins if set, otherwise config value (both may be None).
    pub fn resolve_max_duplicates(&self, cli: Option<usize>) -> Option<usize> {
        cli.or(self.max_duplicates)
    }

    pub fn resolve_max_dup_ratio(&self, cli: Option<f64>) -> Option<f64> {
        cli.or(self.max_dup_ratio)
    }
}

/// Configuration for `km score`.
#[derive(Debug, Default, Deserialize)]
pub struct ScoreConfig {
    /// Scoring model: `cogcom` (default), `cogcom-0.35` or `legacy`. CLI `--model` takes precedence.
    pub model: Option<String>,
    /// CI gate: fail if score is below this grade. CLI `--fail-below` takes precedence.
    pub fail_below: Option<String>,
}

impl ScoreConfig {
    pub const DEFAULT_MODEL: &'static str = "cogcom";

    pub fn resolve_model(&self, cli: Option<String>) -> String {
        cli.or_else(|| self.model.clone())
            .unwrap_or_else(|| Self::DEFAULT_MODEL.to_string())
    }

    pub fn resolve_fail_below(&self, cli: Option<String>) -> Option<String> {
        cli.or_else(|| self.fail_below.clone())
    }
}

/// Threshold overrides for `km age`.
#[derive(Debug, Default, Deserialize)]
pub struct AgeConfig {
    /// Days since last commit for a file to be Active. CLI `--active-days` takes precedence.
    pub active_days: Option<u64>,
    /// Days since last commit for a file to be Frozen. CLI `--frozen-days` takes precedence.
    pub frozen_days: Option<u64>,
}

impl AgeConfig {
    pub const DEFAULT_ACTIVE_DAYS: u64 = 90;
    pub const DEFAULT_FROZEN_DAYS: u64 = 365;

    pub fn resolve_active_days(&self, cli: Option<u64>) -> u64 {
        cli.or(self.active_days)
            .unwrap_or(Self::DEFAULT_ACTIVE_DAYS)
    }

    pub fn resolve_frozen_days(&self, cli: Option<u64>) -> u64 {
        cli.or(self.frozen_days)
            .unwrap_or(Self::DEFAULT_FROZEN_DAYS)
    }
}

/// Threshold overrides for `km tc`.
#[derive(Debug, Default, Deserialize)]
pub struct TcConfig {
    /// Minimum commits per file to be included. CLI `--min-degree` takes precedence.
    pub min_degree: Option<usize>,
    /// Minimum coupling strength to show. CLI `--min-strength` takes precedence.
    pub min_strength: Option<f64>,
}

impl TcConfig {
    pub const DEFAULT_MIN_DEGREE: usize = 3;

    pub fn resolve_min_degree(&self, cli: Option<usize>) -> usize {
        cli.or(self.min_degree).unwrap_or(Self::DEFAULT_MIN_DEGREE)
    }

    pub fn resolve_min_strength(&self, cli: Option<f64>) -> Option<f64> {
        cli.or(self.min_strength)
    }
}

/// Configuration for `km impact`.
#[derive(Debug, Default, Deserialize)]
pub struct ImpactConfig {
    /// Globs, relative to the repository, of changed files that reach
    /// nothing, besides documentation.
    #[serde(default)]
    pub inert: Vec<String>,
    /// Globs of files that are run rather than used, besides the
    /// conventional task and script directories.
    #[serde(default)]
    pub entry_points: Vec<String>,
}

/// Thresholds of `km map --color-by llm`, on the 0–100 scale of `km score`.
#[derive(Debug, Default, Deserialize)]
pub struct MapConfig {
    /// From this score a file is LLM-friendly.
    pub llm_friendly: Option<f64>,
    /// Below this score a file is an LLM risk.
    pub llm_risk: Option<f64>,
}

impl MapConfig {
    pub const DEFAULT_LLM_FRIENDLY: f64 = 95.0;
    pub const DEFAULT_LLM_RISK: f64 = 70.0;

    /// The friendly and the risk thresholds, in that order.
    pub fn llm_thresholds(&self) -> (f64, f64) {
        (
            self.llm_friendly.unwrap_or(Self::DEFAULT_LLM_FRIENDLY),
            self.llm_risk.unwrap_or(Self::DEFAULT_LLM_RISK),
        )
    }
}

/// Configuration for `km hotspots`.
#[derive(Debug, Default, Deserialize)]
pub struct HotspotsConfig {
    /// Complexity metric: `indent` (default), `cycom`, or `cogcom`.
    /// CLI `--complexity` takes precedence.
    pub complexity: Option<String>,
}

impl HotspotsConfig {
    pub const DEFAULT_COMPLEXITY: &'static str = "indent";

    pub fn resolve_complexity(&self, cli: Option<String>) -> String {
        cli.or_else(|| self.complexity.clone())
            .unwrap_or_else(|| Self::DEFAULT_COMPLEXITY.to_string())
    }
}

impl KimunConfig {
    /// Load `.kimun.toml` from the git root or current directory.
    /// Returns default config if no file is found or it cannot be parsed.
    pub fn load() -> Self {
        Self::try_load().unwrap_or_default()
    }

    /// The configuration of the repository at `root`; defaults when it has
    /// none or it cannot be read.
    pub fn load_from(root: &std::path::Path) -> Self {
        std::fs::read_to_string(root.join(".kimun.toml"))
            .ok()
            .and_then(|content| toml::from_str(&content).ok())
            .unwrap_or_default()
    }

    fn try_load() -> Option<Self> {
        let path = Self::find()?;
        let content = std::fs::read_to_string(path).ok()?;
        toml::from_str(&content).ok()
    }

    /// Prefer the git repository root; fall back to the current directory.
    fn find() -> Option<std::path::PathBuf> {
        if let Ok(repo) = git2::Repository::discover(".")
            && let Some(workdir) = repo.workdir()
        {
            let candidate = workdir.join(".kimun.toml");
            if candidate.exists() {
                return Some(candidate);
            }
        }
        let candidate = std::path::PathBuf::from(".kimun.toml");
        candidate.exists().then_some(candidate)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(toml: &str) -> KimunConfig {
        toml::from_str(toml).expect("valid toml")
    }

    // ── defaults ───────────────────────────────────────────────���────────────

    #[test]
    fn defaults_apply_when_no_config() {
        let cfg = KimunConfig::default();
        assert_eq!(
            cfg.smells.resolve_max_lines(None),
            SmellsConfig::DEFAULT_MAX_LINES
        );
        assert_eq!(
            cfg.smells.resolve_max_params(None),
            SmellsConfig::DEFAULT_MAX_PARAMS
        );
        assert_eq!(
            cfg.dups.resolve_min_lines(None),
            DupsConfig::DEFAULT_MIN_LINES
        );
        assert_eq!(cfg.score.resolve_model(None), ScoreConfig::DEFAULT_MODEL);
        assert_eq!(
            cfg.age.resolve_active_days(None),
            AgeConfig::DEFAULT_ACTIVE_DAYS
        );
        assert_eq!(
            cfg.age.resolve_frozen_days(None),
            AgeConfig::DEFAULT_FROZEN_DAYS
        );
        assert_eq!(
            cfg.tc.resolve_min_degree(None),
            TcConfig::DEFAULT_MIN_DEGREE
        );
        assert_eq!(
            cfg.hotspots.resolve_complexity(None),
            HotspotsConfig::DEFAULT_COMPLEXITY
        );
    }

    #[test]
    fn optional_gates_are_none_by_default() {
        let cfg = KimunConfig::default();
        assert!(cfg.dups.resolve_max_duplicates(None).is_none());
        assert!(cfg.dups.resolve_max_dup_ratio(None).is_none());
        assert!(cfg.score.resolve_fail_below(None).is_none());
        assert!(cfg.tc.resolve_min_strength(None).is_none());
    }

    // ── config file values ────────────────────────────────────────────���──────

    #[test]
    fn smells_config_is_parsed() {
        let cfg = parse("[smells]\nmax_lines = 30\nmax_params = 3\n");
        assert_eq!(cfg.smells.resolve_max_lines(None), 30);
        assert_eq!(cfg.smells.resolve_max_params(None), 3);
    }

    #[test]
    fn dups_config_is_parsed() {
        let cfg = parse("[dups]\nmin_lines = 8\nmax_duplicates = 10\nmax_dup_ratio = 5.0\n");
        assert_eq!(cfg.dups.resolve_min_lines(None), 8);
        assert_eq!(cfg.dups.resolve_max_duplicates(None), Some(10));
        assert_eq!(cfg.dups.resolve_max_dup_ratio(None), Some(5.0));
    }

    #[test]
    fn score_config_is_parsed() {
        let cfg = parse("[score]\nmodel = \"legacy\"\nfail_below = \"B-\"\n");
        assert_eq!(cfg.score.resolve_model(None), "legacy");
        assert_eq!(cfg.score.resolve_fail_below(None).as_deref(), Some("B-"));
    }

    #[test]
    fn age_config_is_parsed() {
        let cfg = parse("[age]\nactive_days = 60\nfrozen_days = 180\n");
        assert_eq!(cfg.age.resolve_active_days(None), 60);
        assert_eq!(cfg.age.resolve_frozen_days(None), 180);
    }

    #[test]
    fn tc_config_is_parsed() {
        let cfg = parse("[tc]\nmin_degree = 5\nmin_strength = 0.5\n");
        assert_eq!(cfg.tc.resolve_min_degree(None), 5);
        assert_eq!(cfg.tc.resolve_min_strength(None), Some(0.5));
    }

    #[test]
    fn hotspots_config_is_parsed() {
        let cfg = parse("[hotspots]\ncomplexity = \"cogcom\"\n");
        assert_eq!(cfg.hotspots.resolve_complexity(None), "cogcom");
    }

    // ── CLI overrides config ─────────────────────────────────────────────────

    #[test]
    fn cli_overrides_smells_config() {
        let cfg = parse("[smells]\nmax_lines = 30\nmax_params = 3\n");
        assert_eq!(cfg.smells.resolve_max_lines(Some(100)), 100);
        assert_eq!(cfg.smells.resolve_max_params(Some(10)), 10);
    }

    #[test]
    fn cli_overrides_dups_config() {
        let cfg = parse("[dups]\nmin_lines = 8\nmax_duplicates = 10\nmax_dup_ratio = 5.0\n");
        assert_eq!(cfg.dups.resolve_min_lines(Some(4)), 4);
        assert_eq!(cfg.dups.resolve_max_duplicates(Some(99)), Some(99));
        assert_eq!(cfg.dups.resolve_max_dup_ratio(Some(1.0)), Some(1.0));
    }

    #[test]
    fn cli_overrides_score_config() {
        let cfg = parse("[score]\nmodel = \"legacy\"\nfail_below = \"B-\"\n");
        assert_eq!(cfg.score.resolve_model(Some("cogcom".into())), "cogcom");
        assert_eq!(
            cfg.score.resolve_fail_below(Some("A".into())).as_deref(),
            Some("A")
        );
    }

    #[test]
    fn cli_overrides_age_config() {
        let cfg = parse("[age]\nactive_days = 60\nfrozen_days = 180\n");
        assert_eq!(cfg.age.resolve_active_days(Some(30)), 30);
        assert_eq!(cfg.age.resolve_frozen_days(Some(730)), 730);
    }

    #[test]
    fn cli_overrides_tc_config() {
        let cfg = parse("[tc]\nmin_degree = 5\nmin_strength = 0.5\n");
        assert_eq!(cfg.tc.resolve_min_degree(Some(1)), 1);
        assert_eq!(cfg.tc.resolve_min_strength(Some(0.9)), Some(0.9));
    }

    #[test]
    fn map_thresholds_default_and_override() {
        assert_eq!(KimunConfig::default().map.llm_thresholds(), (95.0, 70.0));
        let cfg = parse("[map]\nllm_friendly = 90\nllm_risk = 60\n");
        assert_eq!(cfg.map.llm_thresholds(), (90.0, 60.0));
    }

    #[test]
    fn the_agents_of_the_docs_section_are_parsed() {
        let cfg = parse(
            "[docs.agents.codex]\nfiles = [\"A.md\"]\nselect = \"first\"\nmax_bytes = 9\n[docs.agents.gemini]\nfiles = []\n",
        );
        let codex = &cfg.docs.agents["codex"];
        assert_eq!(codex.files.as_deref(), Some(&["A.md".to_string()][..]));
        assert_eq!(codex.select, Some(Select::First));
        assert_eq!(codex.max_bytes, Some(9));
        let gemini = &cfg.docs.agents["gemini"];
        assert_eq!(gemini.files.as_deref(), Some(&[][..]));
        assert!(gemini.select.is_none() && gemini.max_bytes.is_none());
    }

    #[test]
    fn exclude_config_is_parsed() {
        let cfg = parse(
            "[exclude]\ndirs = [\"vendor\"]\nextensions = [\"sql\"]\npatterns = [\"legacy/**\"]\n",
        );
        assert_eq!(cfg.exclude.dirs, ["vendor"]);
        assert_eq!(cfg.exclude.extensions, ["sql"]);
        assert_eq!(cfg.exclude.patterns, ["legacy/**"]);
        assert!(KimunConfig::default().exclude.dirs.is_empty());
    }

    #[test]
    fn cli_overrides_hotspots_config() {
        let cfg = parse("[hotspots]\ncomplexity = \"cogcom\"\n");
        assert_eq!(
            cfg.hotspots.resolve_complexity(Some("cycom".into())),
            "cycom"
        );
    }

    // ── partial config (missing fields use defaults) ─────────────────────────

    #[test]
    fn partial_smells_config_uses_defaults_for_missing_fields() {
        let cfg = parse("[smells]\nmax_lines = 20\n");
        assert_eq!(cfg.smells.resolve_max_lines(None), 20);
        assert_eq!(
            cfg.smells.resolve_max_params(None),
            SmellsConfig::DEFAULT_MAX_PARAMS
        );
    }

    #[test]
    fn empty_config_uses_all_defaults() {
        let cfg = parse("");
        assert_eq!(
            cfg.smells.resolve_max_lines(None),
            SmellsConfig::DEFAULT_MAX_LINES
        );
        assert_eq!(
            cfg.dups.resolve_min_lines(None),
            DupsConfig::DEFAULT_MIN_LINES
        );
        assert_eq!(cfg.score.resolve_model(None), ScoreConfig::DEFAULT_MODEL);
        assert!(cfg.score.resolve_fail_below(None).is_none());
    }

    // ── file loading ─────────────────────────────────────────────────────────

    #[test]
    fn load_from_file() {
        use std::io::Write;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(".kimun.toml");
        let mut f = std::fs::File::create(&path).unwrap();
        writeln!(f, "[smells]\nmax_lines = 25\nmax_params = 2").unwrap();

        let content = std::fs::read_to_string(&path).unwrap();
        let cfg: KimunConfig = toml::from_str(&content).unwrap();
        assert_eq!(cfg.smells.resolve_max_lines(None), 25);
        assert_eq!(cfg.smells.resolve_max_params(None), 2);
    }

    #[test]
    fn invalid_toml_falls_back_to_defaults() {
        let result: Result<KimunConfig, _> = toml::from_str("not valid toml ][");
        assert!(result.is_err());
        // load() swallows errors and returns Default
        let cfg = KimunConfig::default();
        assert_eq!(
            cfg.smells.resolve_max_lines(None),
            SmellsConfig::DEFAULT_MAX_LINES
        );
    }

    #[test]
    fn the_blame_section_says_whether_copies_are_followed() {
        let default = KimunConfig::default();
        assert!(default.blame.follows_copies(false));
        assert!(!default.blame.follows_copies(true));
        let off = parse("[blame]\ncopies = false\n");
        assert!(!off.blame.follows_copies(false));
        let on = parse("[blame]\ncopies = true\n");
        assert!(on.blame.follows_copies(false));
        assert!(!on.blame.follows_copies(true));
    }

    #[test]
    fn the_walk_section_reads_submodules() {
        let cfg = parse("[walk]\nsubmodules = true\n");
        assert!(cfg.walk.submodules);
        assert!(cfg.walk.reads_submodules(false));
        let default = KimunConfig::default();
        assert!(!default.walk.submodules);
        assert!(!default.walk.reads_submodules(false));
        assert!(default.walk.reads_submodules(true));
    }

    #[test]
    fn the_walk_section_turns_gitignore_off() {
        let cfg = parse("[walk]\ngitignore = false\n");
        assert!(!cfg.walk.gitignore);
        assert!(!cfg.walk.honors_gitignore(false));
        let default = parse("");
        assert!(default.walk.gitignore);
        assert!(default.walk.honors_gitignore(false));
        assert!(!default.walk.honors_gitignore(true));
        assert!(parse("[walk]\nsubmodules = true\n").walk.gitignore);
    }
}
