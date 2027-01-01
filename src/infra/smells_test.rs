use super::*;

fn found(text: &str, format: Format) -> Vec<(Smell, usize)> {
    scan(text, format)
        .into_iter()
        .map(|f| (f.smell, f.line))
        .collect()
}

#[test]
fn terraform_security_group_and_database() {
    let text = r#"resource "aws_security_group_rule" "ssh" {
  cidr_blocks = ["0.0.0.0/0"]
}
resource "aws_db_instance" "db" {
  password = "hunter2"
  username = var.user
  other_password = var.db_password
  empty_password = ""
  # TODO: rotate this
}
"#;
    assert_eq!(
        found(text, Format::Hcl),
        [
            (Smell::UnrestrictedAddress, 2),
            (Smell::HardCodedSecret, 5),
            (Smell::EmptyPassword, 8),
            (Smell::SuspiciousComment, 9),
        ]
    );
}

#[test]
fn dockerfile_images_and_last_user() {
    let text = "FROM node AS build\n\
                RUN echo hi | md5sum\n\
                FROM build\n\
                FROM nginx:latest\n\
                FROM --platform=linux/amd64 alpine:3.20\n\
                ADD http://downloads.vendor.io/tool.tgz /tmp/\n\
                USER root\n";
    assert_eq!(
        found(text, Format::Dockerfile),
        [
            (Smell::Unpinned, 1),
            (Smell::WeakCryptography, 2),
            (Smell::Unpinned, 4),
            (Smell::HttpWithoutTls, 6),
            (Smell::AdminByDefault, 7),
        ]
    );
    let dropped = "FROM alpine:3.20\nUSER root\nENV USER=root\nUSER app\n";
    assert!(found(dropped, Format::Dockerfile).is_empty());
}

#[test]
fn github_workflow() {
    let text = "on: pull_request_target\n\
                permissions: write-all\n\
                jobs:\n  build:\n    steps:\n\
                      - uses: actions/checkout@v4\n\
                        with:\n\
                          ref: ${{ github.event.pull_request.head.sha }}\n\
                          token: ${{ secrets.GITHUB_TOKEN }}\n\
                      - uses: actions/setup-node@1d0ff469b7ec7b3cb9d8673fde0c81c44821de2a\n\
                      - uses: ./local/action\n";
    assert_eq!(
        found(text, Format::Yaml),
        [
            (Smell::CiPermissions, 2),
            (Smell::Unpinned, 6),
            (Smell::CiPermissions, 8),
        ]
    );
}

#[test]
fn kubernetes_and_compose() {
    let text = "spec:\n  containers:\n    - image: redis\n\
                      securityContext:\n        privileged: true\n        runAsUser: 0\n\
                services:\n  db:\n    image: postgres:16\n    environment:\n\
                      - POSTGRES_PASSWORD=postgres\n\
                      - API_URL=http://api:8080\n\
                      - DOCS=http://localhost/docs\n\
                      - REMOTE=http://registry.example.com\n\
                      - METRICS=http://prometheus.monitoring.svc:9090\n\
                      - image: <YOUR-IMAGE>\n";
    assert_eq!(
        found(text, Format::Yaml),
        [
            (Smell::Unpinned, 3),
            (Smell::AdminByDefault, 5),
            (Smell::AdminByDefault, 6),
            (Smell::HardCodedSecret, 11),
        ]
    );
}

#[test]
fn secrets_are_never_in_the_detail() {
    let text = "token: ghp_abcdefghijklmnopqrstuvwxyz0123456789\n";
    let smells = scan(text, Format::Yaml);
    assert_eq!(smells.len(), 1, "one secret per line");
    assert!(!smells[0].detail.contains("ghp_"));
}

#[test]
fn a_key_after_a_multibyte_character_is_read() {
    let text = "env:\n  ○_○: &versions \"3.12 3.13\"\n\
                steps:\n  - run: |\n      echo \"📦version=1\"\n      echo “TOKEN=hunter2”\n";
    assert_eq!(found(text, Format::Yaml), [(Smell::HardCodedSecret, 6)]);
    let byte_order_mark = "\u{feff}password: hunter2\n";
    assert_eq!(
        found(byte_order_mark, Format::Yaml),
        [(Smell::HardCodedSecret, 1)]
    );
}

#[test]
fn comments_name_no_smell_but_a_suspicious_one() {
    let text = "# password: hunter2 and http://evil.com with md5\n";
    assert!(found(text, Format::Yaml).is_empty());
    let text = "# HACK: workaround for the bug\nkey: value # FIXME\n";
    assert_eq!(
        found(text, Format::Yaml),
        [(Smell::SuspiciousComment, 1), (Smell::SuspiciousComment, 2)]
    );
}

#[test]
fn a_terraform_image_is_no_container() {
    let text = "boot_disk {\n  image = \"debian-cloud/debian-11\"\n}\n";
    assert!(found(text, Format::Hcl).is_empty());
}

#[test]
fn the_permission_to_ask_for_a_token_holds_none() {
    let workflow = "permissions:\n  contents: read\n  id-token: write\n\
                    jobs:\n  deploy:\n    permissions:\n      \
                    id-token: 'write' # OIDC\n";
    assert!(found(workflow, Format::Yaml).is_empty());
}

#[test]
fn a_token_kept_under_the_same_key_is_a_secret() {
    let kubeconfig = "config:\n  id-token: eyJhbGciOiJSUzI1NiJ9.eyJzdWIiOiJ4In0.c2ln\n";
    assert_eq!(
        found(kubeconfig, Format::Yaml),
        [(Smell::HardCodedSecret, 2)]
    );
}

#[test]
fn a_level_of_access_under_another_key_is_a_secret() {
    let compose = "POSTGRES_PASSWORD: write\napi_token: read\n";
    assert_eq!(
        found(compose, Format::Yaml),
        [(Smell::HardCodedSecret, 1), (Smell::HardCodedSecret, 2)]
    );
    let dockerfile = "ENV DB_PASSWORD=write\nARG NPM_TOKEN=read\n";
    assert_eq!(
        found(dockerfile, Format::Dockerfile),
        [(Smell::HardCodedSecret, 1), (Smell::HardCodedSecret, 2)]
    );
    let terraform = "password = \"write\"\n";
    assert_eq!(found(terraform, Format::Hcl), [(Smell::HardCodedSecret, 1)]);
}

#[test]
fn ansible_becomes_root_without_smell() {
    let text = "- hosts: all\n  become_user: root\n  remote_user: root\n";
    assert_eq!(found(text, Format::Yaml), [(Smell::AdminByDefault, 3)]);
}

fn details(text: &str, format: Format) -> Vec<&str> {
    scan(text, format).into_iter().map(|f| f.detail).collect()
}

/// Every `hunter2` and `w0rd` stands for a secret: no detail may hold it,
/// whatever the line reader takes it for.
#[test]
fn no_detail_quotes_the_source() {
    let token = "ghp_abcdefghijklmnopqrstuvwxyz0123456789";
    let dockerfile = [
        format!("# TODO password=hunter2 {token}"),
        "# TODO remove hunter2".into(),
        "RUN curl http://user:hunter2@repo.vendor.io/x".into(),
        "RUN curl \"http://repo.vendor.io/x?image=alpine&token=hunter2\"".into(),
        "RUN IMAGE=alpine PASSWORD=hunter2 ./deploy".into(),
        "RUN curl \"http://bot:uses=hunter2@repo.vendor.io/file\"".into(),
        "RUN curl 'http://bot:hunter2_password=x@repo.vendor.io/file'".into(),
        "RUN curl \"http://bot:hunter2_password=x'y@repo.vendor.io/file\"".into(),
        "RUN curl -u 'bot:hunter2_password=x' https://repo.vendor.io/file".into(),
        "RUN curl http://localhost&&DB_PASSWORD=p@ss.w0rd ./deploy".into(),
        "ENV PASSWORD=\"correct horse image=hunter2\"".into(),
        "ENV URL //bot:hunter2@h/db_password=x".into(),
        "ENV WEBHOOK http://hooks.vendor.io/services/T0/hunter2?access_token=x".into(),
        format!("FROM {token}"),
    ];
    let yaml = [
        "environment: [URL=http://localhost,DB_PASSWORD=p@ss.w0rd]".into(),
        "- {uses: actions/checkout@v4, with: {token: hunter2}}".into(),
        "- uses: https://git.vendor.io?contact=ops@corp.io&token=hunter2".into(),
        "- uses: //bot:hunter2@git.vendor.io/o/checkout@v4".into(),
        "url: \"http://hunter2\\u0040repo.vendor.io/api\"".into(),
        "url: 'http://hunter.two''w0rd@repo.vendor.io'".into(),
        "url: \"http://[v1.hunter2]/\"".into(),
        "db_user: \"root:hunter2\"".into(),
        format!("image: registry.io/x{token}"),
    ];
    let cases = dockerfile
        .into_iter()
        .map(|text: String| (text, Format::Dockerfile))
        .chain(yaml.into_iter().map(|text: String| (text, Format::Yaml)));
    for (text, format) in cases {
        let secret = |d: &&str| ["hunter", "w0rd", "ghp_"].iter().any(|s| d.contains(s));
        assert!(!details(&text, format).iter().any(secret), "{text}");
    }
}

#[test]
fn a_detail_says_what_was_found() {
    for (text, detail) in [
        ("db_password: hunter2", "a secret key holds a literal"),
        ("db_password: \"\"", "a password is empty"),
        ("user: root", "runs as root or with every privilege"),
        ("cidr: 0.0.0.0/0", "allows every address"),
        ("url: http://repo.vendor.io/x", "a URL over plain HTTP"),
        ("image: alpine", "image has no tag"),
        ("image: alpine:latest", "image is on `latest`"),
        ("- uses: o/checkout@v4", "action is not pinned to a commit"),
        ("key: value # fixme later", "FIXME comment"),
    ] {
        assert_eq!(details(text, Format::Yaml), [detail], "{text}");
    }
    assert_eq!(
        details("FROM alpine:3.20\nUSER 0:0\n", Format::Dockerfile),
        ["the last user of the image is root"]
    );
}
