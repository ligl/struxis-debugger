#[path = "../build/nautilus_version.rs"]
mod nautilus_version;

use std::path::Path;

use toml::Table;

fn manifest(version: &str, rev: &str, capitus: bool) -> Table {
    let section = if capitus {
        "workspace.dependencies"
    } else {
        "dependencies"
    };
    format!(
        r#"
[{section}]
nautilus-model = {{ version = "{version}", git = "https://example.com/nautilus.git", rev = "{rev}", default-features = false }}
"#
    )
    .parse()
    .unwrap()
}

fn lock(version: &str, rev: &str, capitus: bool) -> Table {
    let extra = if capitus {
        format!(
            r#"
[[package]]
name = "nautilus-binance"
version = "{version}"
source = "git+https://example.com/nautilus.git?rev={rev}#{rev}"
"#
        )
    } else {
        String::new()
    };
    format!(
        r#"
version = 4

[[package]]
name = "nautilus-model"
version = "{version}"
source = "git+https://example.com/nautilus.git?rev={rev}#{rev}"
{extra}
"#
    )
    .parse()
    .unwrap()
}

fn verify(
    capitus_manifest: &Table,
    debugger_manifest: &Table,
    capitus_lock: &Table,
    debugger_lock: &Table,
) -> Result<(), String> {
    nautilus_version::check_documents(
        capitus_manifest,
        debugger_manifest,
        capitus_lock,
        debugger_lock,
    )
}

#[test]
fn current_sibling_checkout() {
    let debugger = Path::new(env!("CARGO_MANIFEST_DIR"));
    nautilus_version::check(debugger, &debugger.join("../capitus")).unwrap();
}

#[test]
fn aligned_upgrade_with_capitus_superset_passes() {
    for (version, rev) in [("1.2.3", "old-rev"), ("2.0.0", "new-rev")] {
        assert!(
            verify(
                &manifest(version, rev, true),
                &manifest(version, rev, false),
                &lock(version, rev, true),
                &lock(version, rev, false),
            )
            .is_ok()
        );
    }
}

#[test]
fn stale_debugger_manifest_version_fails() {
    let error = verify(
        &manifest("2.0.0", "same-rev", true),
        &manifest("1.2.3", "same-rev", false),
        &lock("2.0.0", "same-rev", true),
        &lock("2.0.0", "same-rev", false),
    )
    .unwrap_err();
    assert!(error.contains("nautilus-model") && error.contains("version"));
    assert!(error.contains("2.0.0") && error.contains("1.2.3"));
}

#[test]
fn equal_versions_with_different_revisions_fail() {
    let error = verify(
        &manifest("2.0.0", "cap-rev", true),
        &manifest("2.0.0", "debug-rev", false),
        &lock("2.0.0", "cap-rev", true),
        &lock("2.0.0", "cap-rev", false),
    )
    .unwrap_err();
    assert!(error.contains("nautilus-model") && error.contains("rev"));
    assert!(error.contains("cap-rev") && error.contains("debug-rev"));
}

#[test]
fn stale_dev_dependency_fails_but_test_support_is_allowed() {
    let capitus = manifest("2.0.0", "new-rev", true);
    let mut debugger = manifest("2.0.0", "new-rev", false);
    let dev: Table = r#"
[dev-dependencies]
nautilus-model = { version = "2.0.0", git = "https://example.com/nautilus.git", rev = "new-rev", default-features = false, features = ["test-support"] }
"#
    .parse()
    .unwrap();
    debugger.extend(dev);
    let capitus_lock = lock("2.0.0", "new-rev", true);
    let debugger_lock = lock("2.0.0", "new-rev", false);
    assert!(verify(&capitus, &debugger, &capitus_lock, &debugger_lock).is_ok());

    debugger
        .get_mut("dev-dependencies")
        .and_then(toml::Value::as_table_mut)
        .and_then(|dependencies| dependencies.get_mut("nautilus-model"))
        .and_then(toml::Value::as_table_mut)
        .unwrap()
        .insert("rev".to_owned(), toml::Value::String("old-rev".to_owned()));
    let error = verify(&capitus, &debugger, &capitus_lock, &debugger_lock).unwrap_err();
    assert!(error.contains("dev-dependencies") && error.contains("old-rev"));
}

#[test]
fn stale_lock_version_fails_even_when_manifests_agree() {
    let error = verify(
        &manifest("2.0.0", "new-rev", true),
        &manifest("2.0.0", "new-rev", false),
        &lock("2.0.0", "new-rev", true),
        &lock("1.2.3", "new-rev", false),
    )
    .unwrap_err();
    assert!(error.contains("lock mismatch for nautilus-model"));
    assert!(error.contains("2.0.0") && error.contains("1.2.3"));
}

#[test]
fn equal_lock_versions_with_different_resolved_git_sources_fail() {
    let error = verify(
        &manifest("2.0.0", "new-rev", true),
        &manifest("2.0.0", "new-rev", false),
        &lock("2.0.0", "new-rev", true),
        &lock("2.0.0", "old-rev", false),
    )
    .unwrap_err();
    assert!(error.contains("lock mismatch for nautilus-model"));
    assert!(error.contains("old-rev") && error.contains("new-rev"));
}

#[test]
fn debugger_package_absent_from_capitus_fails() {
    let error = verify(
        &manifest("2.0.0", "new-rev", true),
        &manifest("2.0.0", "new-rev", false),
        &lock("2.0.0", "new-rev", false),
        &lock("2.0.0", "new-rev", true),
    )
    .unwrap_err();
    assert!(error.contains("nautilus-binance") && error.contains("absent"));
}

#[test]
fn duplicate_nautilus_package_is_rejected() {
    let capitus = manifest("2.0.0", "new-rev", true);
    let debugger = manifest("2.0.0", "new-rev", false);
    let mut duplicate = lock("2.0.0", "new-rev", false);
    let packages = duplicate
        .get_mut("package")
        .and_then(toml::Value::as_array_mut)
        .unwrap();
    packages.push(packages[0].clone());
    let error = verify(
        &capitus,
        &debugger,
        &lock("2.0.0", "new-rev", true),
        &duplicate,
    )
    .unwrap_err();
    assert!(error.contains("multiple resolved packages named nautilus-model"));
}

#[test]
fn missing_lock_source_fails_closed() {
    let bad_lock: Table = r#"
version = 4
[[package]]
name = "nautilus-model"
version = "2.0.0"
"#
    .parse()
    .unwrap();
    let error = verify(
        &manifest("2.0.0", "new-rev", true),
        &manifest("2.0.0", "new-rev", false),
        &lock("2.0.0", "new-rev", true),
        &bad_lock,
    )
    .unwrap_err();
    assert!(error.contains("no verifiable source identity"));
}

#[test]
fn missing_capitus_manifest_dependency_fails() {
    let missing: Table = "[workspace.dependencies]".parse().unwrap();
    let error = verify(
        &missing,
        &manifest("2.0.0", "new-rev", false),
        &lock("2.0.0", "new-rev", true),
        &lock("2.0.0", "new-rev", false),
    )
    .unwrap_err();
    assert!(error.contains("absent from Capitus workspace dependencies"));
}
