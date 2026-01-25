use super::zip_reader::ZipAssetReader;
use bevy::asset::io::AssetSourceId;
use bevy::{asset::io::AssetSourceBuilder, prelude::*};
use semver::VersionReq;
use serde::Deserialize;
use std::fs;
use std::path::PathBuf;
use thiserror::Error;
use zip::ZipArchive;

#[derive(Deserialize)]
struct DatapackManifest {
    id: String,
    name: String,
    version_req: VersionReq,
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
}

pub fn load_resource_packs()
-> Result<Vec<(AssetSourceId<'static>, AssetSourceBuilder)>, DatapackLoadError> {
    let mut asset_sources = Vec::new();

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

        if !manifest.version_req.matches(&crate::consts::VERSION) {
            println!(
                "Warning: Datapack '{}' supports version {}, current game version is {}",
                manifest.name,
                manifest.version_req,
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

        let asset_source_id = if manifest.id == "default" {
            AssetSourceId::Default
        } else {
            AssetSourceId::Name(manifest.id.clone().into())
        };

        asset_sources.push((
            asset_source_id,
            AssetSourceBuilder::new(move || Box::new(zip_reader.clone())),
        ));

        println!(
            "Loaded datapack: {} (source: {})",
            manifest.name, manifest.id
        );
    }

    println!("Loaded {} datapack(s)", asset_sources.len());
    Ok(asset_sources)
}
