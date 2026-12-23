//! Catalog-backed discovery of exact BarType streams for Origin Load.
//!
//! Discovery enumerates Catalog file metadata only; it does not decode full bar
//! streams. A candidate is selectable only after Nautilus parses its exact
//! BarType and Catalog instrument metadata resolves the corresponding instrument.

use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    str::FromStr,
};

use anyhow::{Context, Result, bail};
use nautilus_model::{
    data::{BarType, NautilusDataType},
    identifiers::InstrumentId,
    instruments::Instrument,
};
use nautilus_persistence::{
    backend::parquet::{catalog::ParquetDataCatalog, io::read_parquet_schema_from_object_store},
    catalog::types::CatalogDataType,
};
use serde::Serialize;

/// The Catalog root used by the standalone Debugger during development.
pub(crate) fn configured_catalog_root() -> PathBuf {
    std::env::var_os("CAPITUS_STRUXIS_DEBUGGER_CATALOG_DIR").map_or_else(
        || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("test_data/catalog"),
        PathBuf::from,
    )
}

/// Frontend-safe metadata for one discovered Catalog bar stream.
///
/// `id` is a stable selection key for the discovered entry. `bar_type` is
/// populated only when file schema metadata parses as an exact Nautilus
/// BarType. Unavailable entries remain visible with a diagnostic.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CatalogDatasetEntry {
    pub(crate) id: String,
    pub(crate) bar_type: Option<String>,
    pub(crate) instrument_id: Option<String>,
    pub(crate) timeframe: Option<String>,
    pub(crate) available: bool,
    pub(crate) diagnostic: Option<String>,
}

/// Lists Catalog BarType streams without loading their complete data sequences.
///
/// Catalog paths locate files, but are not the identity authority: Nautilus
/// removes slashes and rewrites carets when forming directory names. Read
/// each Parquet footer to recover the exact BarType, without decoding rows.
/// A stream is selectable only if Nautilus can address exactly those files
/// and its corresponding Instrument metadata is available.
pub(crate) fn discover_catalog_datasets(catalog_path: &Path) -> Result<Vec<CatalogDatasetEntry>> {
    if !catalog_path.is_dir() {
        bail!(
            "Configured Catalog directory does not exist: {}",
            catalog_path.display()
        );
    }

    let catalog = ParquetDataCatalog::from_uri(catalog_path, None, None, None, None)
        .context("Open Catalog for discovery")?;
    let bar_data_type = CatalogDataType::from(NautilusDataType::Bar);
    let bar_files = catalog
        .query_files(&bar_data_type, None, None, None)
        .with_context(|| {
            format!(
                "Failed to discover Bar streams in Catalog {}",
                catalog_path.display()
            )
        })?;

    let mut candidates: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut entries = Vec::new();
    for file in bar_files {
        match read_bar_type(&catalog, &file) {
            Ok(bar_type) => {
                candidates
                    .entry(bar_type.to_string())
                    .or_default()
                    .insert(file);
            }
            Err(error) => entries.push(unavailable(
                format!("Catalog file: {file}"),
                None,
                None,
                format!("Cannot identify Catalog BarType from Parquet metadata: {error:#}"),
            )),
        }
    }

    for (candidate, files) in candidates {
        entries.push(resolve_candidate(
            &catalog,
            &bar_data_type,
            candidate,
            &files,
        ));
    }
    entries.sort_by(|left, right| left.id.cmp(&right.id));
    Ok(entries)
}

fn read_bar_type(catalog: &ParquetDataCatalog, file: &str) -> Result<BarType> {
    let object_path = catalog.to_object_path_parsed(file)?;
    catalog.execute_async(|| async {
        let schema =
            read_parquet_schema_from_object_store(catalog.object_store.clone(), &object_path)
                .await?;
        let value = schema
            .metadata()
            .get("bar_type")
            .context("Missing bar_type")?;
        BarType::from_str(value).map_err(|error| anyhow::anyhow!("Invalid bar_type: {error}"))
    })
}

fn resolve_candidate(
    catalog: &ParquetDataCatalog,
    bar_data_type: &CatalogDataType,
    candidate: String,
    files: &BTreeSet<String>,
) -> CatalogDatasetEntry {
    let parsed = match BarType::from_str(&candidate) {
        Ok(bar_type) => bar_type,
        Err(error) => {
            return unavailable(
                candidate,
                None,
                None,
                format!("Catalog BarType metadata is invalid: {error}"),
            );
        }
    };

    let instrument_id: InstrumentId = parsed.instrument_id();
    let instrument_filter = instrument_id.to_string();
    // The public BarType query may address a shared, sanitized directory.
    // Never offer a stream when its actual file set includes another BarType
    // or an unreadable footer, or when a correctly identified file is misplaced.
    let queried = catalog.query_files(bar_data_type, Some(vec![candidate.clone()]), None, None);
    match queried {
        Ok(queried)
            if queried.len() == files.len() && queried.iter().all(|file| files.contains(file)) => {}
        Ok(_) => {
            return unavailable(
                candidate,
                Some(parsed.to_string()),
                Some(instrument_filter),
                "Catalog BarType query does not address exactly its identified files (ambiguous or misplaced data)".to_owned(),
            );
        }
        Err(error) => {
            return unavailable(
                candidate,
                Some(parsed.to_string()),
                Some(instrument_filter),
                format!("Failed to resolve Catalog BarType files: {error}"),
            );
        }
    }
    let instruments =
        match catalog.query_instruments(Some(std::slice::from_ref(&instrument_filter))) {
            Ok(instruments) => instruments,
            Err(error) => {
                return unavailable(
                    candidate,
                    Some(parsed.to_string()),
                    Some(instrument_filter),
                    format!("Failed to resolve Catalog Instrument metadata: {error}"),
                );
            }
        };

    if !instruments
        .iter()
        .any(|instrument| instrument.id() == instrument_id)
    {
        return unavailable(
            candidate,
            Some(parsed.to_string()),
            Some(instrument_filter),
            "No matching Instrument metadata exists in this Catalog".to_owned(),
        );
    }

    CatalogDatasetEntry {
        id: candidate,
        bar_type: Some(parsed.to_string()),
        instrument_id: Some(instrument_id.to_string()),
        timeframe: Some(parsed.spec().to_string()),
        available: true,
        diagnostic: None,
    }
}

fn unavailable(
    id: String,
    bar_type: Option<String>,
    instrument_id: Option<String>,
    diagnostic: String,
) -> CatalogDatasetEntry {
    CatalogDatasetEntry {
        id,
        bar_type,
        instrument_id,
        timeframe: None,
        available: false,
        diagnostic: Some(diagnostic),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nautilus_model::{
        data::Bar,
        instruments::{
            InstrumentAny,
            stubs::{audusd_sim, currency_pair_btcusdt},
        },
        types::{Price, Quantity},
    };

    struct TestCatalog(PathBuf);

    impl TestCatalog {
        fn new() -> Self {
            let path =
                std::env::temp_dir().join(format!("catalog discovery-{}", uuid::Uuid::new_v4()));
            std::fs::create_dir_all(&path).unwrap();
            Self(path)
        }

        fn open(&self) -> ParquetDataCatalog {
            ParquetDataCatalog::new(&self.0, None, None, None, None)
        }
    }

    impl Drop for TestCatalog {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn fixture_bar(bar_type: &str, ts: u64) -> Bar {
        let (open, high, low, close, volume) = if bar_type == BTC {
            ("65000.00", "65100.00", "64900.00", "65050.00", "1.000000")
        } else {
            ("0.65000", "0.65100", "0.64900", "0.65050", "100")
        };
        Bar::new(
            BarType::from_str(bar_type).unwrap(),
            Price::from(open),
            Price::from(high),
            Price::from(low),
            Price::from(close),
            Quantity::from(volume),
            ts.into(),
            ts.into(),
        )
    }

    const AUD: &str = "AUD/USD.SIM-5-MINUTE-LAST-EXTERNAL";
    const BTC: &str = "BTCUSDT.BINANCE-5-MINUTE-LAST-EXTERNAL";

    #[test]
    fn discovers_exact_bar_types_from_parquet_footers() {
        let root = TestCatalog::new();
        let mut catalog = root.open();
        catalog
            .write_instruments(vec![
                InstrumentAny::CurrencyPair(audusd_sim()),
                InstrumentAny::CurrencyPair(currency_pair_btcusdt()),
            ])
            .unwrap();
        let aud = fixture_bar(AUD, 100);
        let aud_next = fixture_bar(AUD, 300);
        let btc = fixture_bar(BTC, 200);
        catalog.write_to_parquet(&[aud], None, None, None).unwrap();
        catalog
            .write_to_parquet(&[aud_next], None, None, None)
            .unwrap();
        catalog.write_to_parquet(&[btc], None, None, None).unwrap();

        let entries = discover_catalog_datasets(&root.0).unwrap();
        assert_eq!(entries.len(), 2, "{entries:?}");
        for expected in [AUD, BTC] {
            let entry = entries.iter().find(|entry| entry.id == expected).unwrap();
            assert!(entry.available, "{entry:?}");
            assert_eq!(entry.bar_type.as_deref(), Some(expected));
        }
        assert_eq!(
            catalog
                .bars()
                .identifiers(vec![AUD.to_owned()])
                .execute()
                .unwrap(),
            vec![aud, aud_next]
        );
    }

    #[test]
    fn ambiguous_sanitized_directory_is_not_selectable() {
        let root = TestCatalog::new();
        let catalog = root.open();
        catalog
            .write_instruments(vec![InstrumentAny::CurrencyPair(audusd_sim())])
            .unwrap();
        catalog
            .write_to_parquet(&[fixture_bar(AUD, 100)], None, None, None)
            .unwrap();
        catalog
            .write_to_parquet(
                &[fixture_bar("AUDUSD.SIM-5-MINUTE-LAST-EXTERNAL", 200)],
                None,
                None,
                None,
            )
            .unwrap();

        let entries = discover_catalog_datasets(&root.0).unwrap();
        assert_eq!(entries.len(), 2, "{entries:?}");
        assert!(entries.iter().all(|entry| !entry.available), "{entries:?}");
    }

    #[test]
    fn unreadable_footer_is_not_treated_as_a_bar_type() {
        let root = TestCatalog::new();
        let catalog = root.open();
        catalog
            .write_instruments(vec![InstrumentAny::CurrencyPair(audusd_sim())])
            .unwrap();
        catalog
            .write_to_parquet(&[fixture_bar(AUD, 100)], None, None, None)
            .unwrap();
        let directory = root.0.join("data/bars/AUDUSD.SIM-5-MINUTE-LAST-EXTERNAL");
        let path = std::fs::read_dir(directory)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .find(|path| path.extension().is_some_and(|ext| ext == "parquet"))
            .unwrap();
        std::fs::write(path, b"not parquet").unwrap();

        let entries = discover_catalog_datasets(&root.0).unwrap();
        assert_eq!(entries.len(), 1, "{entries:?}");
        assert!(!entries[0].available);
        assert!(entries[0].bar_type.is_none());
        assert!(
            entries[0]
                .diagnostic
                .as_deref()
                .unwrap()
                .contains("Parquet metadata")
        );
    }

    #[test]
    fn discovers_test_catalog_streams_from_catalog_metadata() {
        let catalog_path = super::configured_catalog_root();
        assert!(
            catalog_path.is_dir(),
            "expected test Catalog at {}",
            catalog_path.display()
        );

        let entries = super::discover_catalog_datasets(&catalog_path)
            .expect("Catalog stream discovery should succeed");
        assert!(
            !entries.is_empty(),
            "test Catalog should contain Bar streams"
        );

        let expected = entries
            .iter()
            .find(|entry| {
                entry.bar_type.as_deref() == Some("BTCUSDT-PERP.BINANCE-5-MINUTE-LAST-EXTERNAL")
            })
            .expect("expected BTCUSDT perpetual 5-minute stream");
        assert!(expected.available, "{:?}", expected.diagnostic);
        assert_eq!(
            expected.instrument_id.as_deref(),
            Some("BTCUSDT-PERP.BINANCE")
        );
        assert_eq!(expected.timeframe.as_deref(), Some("5-MINUTE-LAST"));
    }
}
