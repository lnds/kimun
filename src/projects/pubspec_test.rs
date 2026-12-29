use super::*;

#[test]
fn dependencies_are_read_by_name_or_path() {
    let manifest = read(
        r#"
name: "app" # the app
workspace:
  - packages/core
environment:
  sdk: ^3.8.0
dependencies:
  flutter:
    sdk: flutter
  core:
    path: ../core # local
  remote:
    git:
      url: https://example.com/mono.git
      path: packages/remote
  inline: {path: "../inline"}
  inline_git: {git: {url: https://example.com/mono.git, path: packages/inline}}
  dio: ^5.8.0

dev_dependencies:
  lints: any
"#,
    );
    let dep = |target, scope| RawDep { target, scope };
    let name = |name: &str| DepTarget::Name(name.to_string());
    let path = |path: &str| DepTarget::Path(PathBuf::from(path));
    let expected = Manifest {
        name: Some("app".to_string()),
        deps: vec![
            dep(name("flutter"), Scope::Runtime),
            dep(path("../core"), Scope::Runtime),
            dep(name("remote"), Scope::Runtime),
            dep(path("../inline"), Scope::Runtime),
            dep(name("inline_git"), Scope::Runtime),
            dep(name("dio"), Scope::Runtime),
            dep(name("lints"), Scope::Dev),
        ],
        is_workspace_root: true,
        ..Manifest::default()
    };
    assert_eq!(manifest, expected);
}
