use crate::helpers;

#[test]
fn an_invalid_configuration_in_the_current_directory_is_reported() {
    let dir = tempfile::tempdir().unwrap();
    let cargo_toml = r#"
[package]
name = "test"
version = "0.1.0"

[package.metadata.k-releaser]
release_commits = "^feat:"
"#;
    fs_err::write(dir.path().join("Cargo.toml"), cargo_toml).unwrap();
    fs_err::create_dir(dir.path().join("src")).unwrap();
    fs_err::write(dir.path().join("src/lib.rs"), "").unwrap();

    let assert = helpers::cmd::release_plz_cmd()
        .current_dir(dir.path())
        .args(["config", "show"])
        .assert()
        .failure();

    let stderr = String::from_utf8_lossy(&assert.get_output().stderr);
    assert!(
        stderr.contains("unknown field `release_commits`"),
        "{stderr}"
    );
}
