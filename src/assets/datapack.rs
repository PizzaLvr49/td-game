use super::validate::is_valid_datapack_id;
use super::zip_reader::ZipAssetReader;
use bevy::{asset::io::AssetSourceBuilder, prelude::*};
use semver::VersionReq;
use serde::Deserialize;
use std::fs;
use std::path::PathBuf;
use thiserror::Error;
use zip::ZipArchive;

#[derive(Deserialize, Debug)]
pub struct DatapackManifest {
    pub id: String,
    pub name: String,
    pub version_req: Option<VersionReq>,
}

#[derive(Debug, Error)]
pub enum DatapackLoadError {
    #[error("Failed to read datapacks directory: {0}")]
    ReadDir(#[from] std::io::Error),
    #[error("Failed to open zip file {path:?}: {source}")]
    OpenZip {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("Failed to read zip archive {path:?}: {source}")]
    ReadZip {
        path: PathBuf,
        source: zip::result::ZipError,
    },
    #[error("Manifest not found in {path:?}")]
    ManifestNotFound { path: PathBuf },
    #[error("Failed to parse manifest in {path:?}: {source}")]
    ManifestParse {
        path: PathBuf,
        source: Box<ron::error::SpannedError>,
    },
    #[error("Illegal datapack Id: '{0}'")]
    IllegalId(String),
}

#[derive(Debug, Resource)]
pub struct LoadedPacks(pub Vec<DatapackManifest>);

pub fn load_resource_packs(app: &mut App) -> Result<(), DatapackLoadError> {
    let mut asset_sources = Vec::new();
    let mut manifests = Vec::new();

    println!("Looking for datapacks in 'datapacks' folder...");

    let entries = fs::read_dir("datapacks")?;

    for entry in entries.flatten() {
        let path = entry.path();
        println!("Found file: {}", path.display());

        if path.extension().and_then(|s| s.to_str()) != Some("zip") {
            continue;
        }

        let manifest = {
            let file = fs::File::open(&path).map_err(|source| DatapackLoadError::OpenZip {
                path: path.clone(),
                source,
            })?;

            let mut archive =
                ZipArchive::new(file).map_err(|source| DatapackLoadError::ReadZip {
                    path: path.clone(),
                    source,
                })?;

            let manifest_file = archive
                .by_name("manifest.ron")
                .map_err(|_| DatapackLoadError::ManifestNotFound { path: path.clone() })?;

            crate::consts::RON_OPTIONS
                .from_reader::<_, DatapackManifest>(manifest_file)
                .map_err(|source| DatapackLoadError::ManifestParse {
                    path: path.clone(),
                    source: Box::new(source),
                })?
        };

        if !is_valid_datapack_id(&manifest.id) {
            return Err(DatapackLoadError::IllegalId(manifest.id));
        }

        if !manifest
            .version_req
            .as_ref()
            .map(|req| req.matches(&crate::consts::VERSION))
            .unwrap_or(true)
        {
            println!(
                "Warning: Datapack '{}' supports version {}, current game version is {}",
                manifest.name,
                manifest
                    .version_req
                    .as_ref()
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "*".to_string()),
                *crate::consts::VERSION
            );
        }

        let file = fs::File::open(&path).map_err(|source| DatapackLoadError::OpenZip {
            path: path.clone(),
            source,
        })?;

        let archive = ZipArchive::new(file).map_err(|source| DatapackLoadError::ReadZip {
            path: path.clone(),
            source,
        })?;

        let zip_reader = ZipAssetReader::from_zip(archive);

        asset_sources.push((
            manifest.id.clone(),
            AssetSourceBuilder::new(move || Box::new(zip_reader.clone())),
        ));

        println!(
            "Loaded datapack: {} (source: {})",
            manifest.name, manifest.id
        );

        manifests.push(manifest);
    }

    for (source_id, builder) in asset_sources {
        app.register_asset_source(source_id, builder);
    }

    manifests.push(DatapackManifest {
        id: "default".to_string(),
        name: "Built in Assets".to_string(),
        version_req: None,
    });

    println!("Loaded {} datapack(s)", manifests.len());

    app.insert_resource(LoadedPacks(manifests));

    Ok(())
}
