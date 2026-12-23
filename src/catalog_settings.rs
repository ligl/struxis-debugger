//! Persist the chosen Catalog directory outside the repository.

use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, ensure};

#[derive(serde::Serialize, serde::Deserialize)]
struct CatalogSettings {
    catalog_directory: PathBuf,
}

pub(crate) fn restored_directory(file: &Path, fallback: PathBuf) -> Result<PathBuf> {
    match fs::read(file) {
        Ok(bytes) => {
            let settings: CatalogSettings =
                serde_json::from_slice(&bytes).context("Read saved Catalog directory")?;
            ensure!(
                settings.catalog_directory.is_absolute(),
                "Saved Catalog directory must be absolute"
            );
            // A missing/moved Catalog remains selected so discovery can explain
            // the problem instead of silently opening a different data source.
            Ok(settings.catalog_directory)
        }
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(fallback),
        Err(error) => Err(error).context("Read Catalog settings"),
    }
}

pub(crate) fn save_directory(file: &Path, directory: &Path) -> Result<()> {
    ensure!(
        directory.is_absolute(),
        "Catalog directory must be absolute"
    );
    let parent = file.parent().context("Catalog settings has no parent")?;
    fs::create_dir_all(parent).context("Create Catalog settings directory")?;
    let bytes = serde_json::to_vec_pretty(&CatalogSettings {
        catalog_directory: directory.to_path_buf(),
    })?;
    // Keep the previous settings intact if writing or replacing fails.
    let temporary = parent.join(format!(".catalog-{}.tmp", uuid::Uuid::new_v4()));
    let result = (|| -> Result<()> {
        fs::write(&temporary, bytes).context("Write Catalog settings")?;
        fs::rename(&temporary, file).context("Replace Catalog settings")?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_directory_overrides_fallback_even_when_missing() {
        let root = std::env::temp_dir().join(format!("catalog-settings-{}", uuid::Uuid::new_v4()));
        let file = root.join("catalog.json");
        let fallback = root.join("fallback");
        let first = root.join("first");
        let second = root.join("second");
        assert_eq!(
            restored_directory(&file, fallback.clone()).unwrap(),
            fallback
        );
        save_directory(&file, &first).unwrap();
        assert_eq!(restored_directory(&file, fallback.clone()).unwrap(), first);
        save_directory(&file, &second).unwrap();
        assert_eq!(restored_directory(&file, fallback).unwrap(), second);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn invalid_path_does_not_replace_saved_directory() {
        let root = std::env::temp_dir().join(format!("catalog-settings-{}", uuid::Uuid::new_v4()));
        let file = root.join("catalog.json");
        let first = root.join("first");
        save_directory(&file, &first).unwrap();
        assert!(save_directory(&file, Path::new("relative")).is_err());
        assert_eq!(
            restored_directory(&file, root.join("fallback")).unwrap(),
            first
        );
        fs::write(&file, b"invalid").unwrap();
        assert!(restored_directory(&file, root.join("fallback")).is_err());
        fs::remove_dir_all(root).unwrap();
    }
}
