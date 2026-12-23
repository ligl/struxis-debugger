use std::{collections::BTreeMap, fs, path::Path};

use toml::{Table, Value};

/// Validate the current sibling checkout, not a hard-coded Nautilus release.
pub(crate) fn check(debugger_root: &Path, capitus_root: &Path) -> Result<(), String> {
    let capitus_manifest = read_table(&capitus_root.join("Cargo.toml"))?;
    let debugger_manifest = read_table(&debugger_root.join("Cargo.toml"))?;
    let capitus_lock = read_table(&capitus_root.join("Cargo.lock"))?;
    let debugger_lock = read_table(&debugger_root.join("Cargo.lock"))?;

    check_documents(
        &capitus_manifest,
        &debugger_manifest,
        &capitus_lock,
        &debugger_lock,
    )
}

fn read_table(path: &Path) -> Result<Table, String> {
    fs::read_to_string(path)
        .map_err(|error| format!("Cannot read {}: {error}", path.display()))?
        .parse::<Table>()
        .map_err(|error| format!("Cannot parse {}: {error}", path.display()))
}

/// Separate the declared dependency and resolved package checks.
pub(crate) fn check_documents(
    capitus_manifest: &Table,
    debugger_manifest: &Table,
    capitus_lock: &Table,
    debugger_lock: &Table,
) -> Result<(), String> {
    check_manifests(capitus_manifest, debugger_manifest)?;
    check_locks(capitus_lock, debugger_lock)
}

fn check_manifests(capitus: &Table, debugger: &Table) -> Result<(), String> {
    let expected_dependencies = capitus
        .get("workspace")
        .and_then(Value::as_table)
        .and_then(|workspace| workspace.get("dependencies"))
        .and_then(Value::as_table)
        .ok_or_else(|| "Capitus Cargo.toml lacks [workspace.dependencies]".to_owned())?;

    let mut checked = 0;
    for section in ["dependencies", "dev-dependencies", "build-dependencies"] {
        let Some(dependencies) = debugger.get(section) else {
            continue;
        };
        let dependencies = dependencies
            .as_table()
            .ok_or_else(|| format!("Debugger Cargo.toml [{section}] is not a table"))?;

        for (name, dependency) in dependencies {
            let package = dependency
                .as_table()
                .and_then(|table| table.get("package"))
                .and_then(Value::as_str)
                .unwrap_or(name);
            if !package.starts_with("nautilus-") {
                continue;
            }

            let actual = dependency
                .as_table()
                .ok_or_else(|| format!("Debugger [{section}].{name} must be a dependency table"))?;
            let expected = expected_dependencies
                .get(package)
                .and_then(Value::as_table)
                .ok_or_else(|| {
                    format!("Nautilus dependency {package} is absent from Capitus workspace dependencies")
                })?;

            // Features may intentionally differ (e.g. test-support), but the
            // version requirement and source selector must agree.
            for field in ["version", "git", "rev", "branch", "tag", "path", "registry"] {
                let capitus_value = expected.get(field);
                let debugger_value = actual.get(field);
                if capitus_value != debugger_value {
                    return Err(format!(
                        "Nautilus dependency mismatch for {package} ({section}.{name}, {field}): Capitus={capitus_value:?}; Debugger={debugger_value:?}"
                    ));
                }
            }
            checked += 1;
        }
    }

    if checked == 0 {
        return Err("Debugger Cargo.toml contains no Nautilus dependencies to check".to_owned());
    }
    Ok(())
}

#[derive(Debug, PartialEq, Eq)]
struct PackageIdentity<'a> {
    version: &'a str,
    source: &'a str,
}

fn locked_nautilus<'a>(
    project: &str,
    lock: &'a Table,
) -> Result<BTreeMap<&'a str, PackageIdentity<'a>>, String> {
    let packages = lock
        .get("package")
        .and_then(Value::as_array)
        .ok_or_else(|| format!("{project} Cargo.lock lacks [[package]] entries"))?;
    let mut result = BTreeMap::new();

    for package in packages {
        let package = package
            .as_table()
            .ok_or_else(|| format!("{project} Cargo.lock contains an invalid package entry"))?;
        let name = package
            .get("name")
            .and_then(Value::as_str)
            .ok_or_else(|| format!("{project} Cargo.lock contains a package without a name"))?;
        if !name.starts_with("nautilus-") {
            continue;
        }

        let version = package
            .get("version")
            .and_then(Value::as_str)
            .ok_or_else(|| format!("{project} Cargo.lock: {name} has no version"))?;
        let source = package
            .get("source")
            .and_then(Value::as_str)
            .ok_or_else(|| {
                format!("{project} Cargo.lock: {name} has no verifiable source identity")
            })?;
        let identity = PackageIdentity { version, source };

        if let Some(previous) = result.insert(name, identity) {
            return Err(format!(
                "{project} Cargo.lock contains multiple resolved packages named {name}: {previous:?}; version={version}, source={source}"
            ));
        }
    }

    if result.is_empty() {
        return Err(format!(
            "{project} Cargo.lock contains no Nautilus packages"
        ));
    }
    Ok(result)
}

fn check_locks(capitus: &Table, debugger: &Table) -> Result<(), String> {
    let expected = locked_nautilus("Capitus", capitus)?;
    let actual = locked_nautilus("Debugger", debugger)?;

    // Capitus has additional runtime/adapter packages; only the Debugger
    // dependency set must be a subset of the Capitus identities.
    for (name, debugger_identity) in actual {
        let capitus_identity = expected.get(name).ok_or_else(|| {
            format!("Debugger Cargo.lock package {name} is absent from Capitus Cargo.lock")
        })?;
        if capitus_identity != &debugger_identity {
            return Err(format!(
                "Nautilus lock mismatch for {name}: Capitus={capitus_identity:?}; Debugger={debugger_identity:?}"
            ));
        }
    }

    Ok(())
}
