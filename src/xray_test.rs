use super::*;

const SHA_A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

#[test]
fn parse_header_reads_commit_lines() {
    let (sha, time) = parse_header(&format!("{SHA_A} 1700000000")).unwrap();
    assert_eq!((sha.as_str(), time), (SHA_A, 1_700_000_000));
}

#[test]
fn parse_header_ignores_nothing_but_commit_lines() {
    for line in [
        "",
        "   ",
        "@@ -1,3 +1,4 @@ fn main()",
        "-removed line",
        "+added line",
        " context line",
        "diff --git a/src/a.py b/src/a.py",
        "index 1234567..89abcde 100644",
        "deadbeef 1700000000",
        &format!("{SHA_A} notanumber"),
        &format!("{SHA_A} 1700000000 extra"),
        &format!("{} 1700000000", "a".repeat(39)),
    ] {
        assert_eq!(parse_header(line), None, "{line}");
    }
}
