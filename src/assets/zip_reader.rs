use bevy::asset::io::{AssetReader, AssetReaderError, PathStream, VecReader};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use std::io::{Read, Seek};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use zip::ZipArchive;

#[derive(Clone)]
pub struct ZipAssetReader {
    files: Arc<HashMap<PathBuf, Vec<u8>>>,
    directories: Arc<HashMap<PathBuf, Vec<PathBuf>>>,
}

impl ZipAssetReader {
    pub fn from_zip<R: Read + Seek>(mut zip: ZipArchive<R>) -> Self {
        let mut files = HashMap::new();
        let mut directories: HashMap<PathBuf, Vec<PathBuf>> = HashMap::new();

        for i in 0..zip.len() {
            let mut file = zip.by_index(i).unwrap();
            let path = PathBuf::from(file.name());

            if path == Path::new("manifest.ron") {
                continue;
            }

            if file.is_dir() {
                directories.entry(path.clone()).or_default();
                continue;
            }

            let mut bytes = Vec::new();
            file.read_to_end(&mut bytes).unwrap();

            let parent = path.parent().unwrap_or(Path::new("")).to_path_buf();
            directories.entry(parent).or_default().push(path.clone());

            files.insert(path, bytes);
        }

        Self {
            files: Arc::new(files),
            directories: Arc::new(directories),
        }
    }
}

impl AssetReader for ZipAssetReader {
    async fn read<'a>(&'a self, path: &'a Path) -> Result<VecReader, AssetReaderError> {
        self.files
            .get(path)
            .map(|data| VecReader::new(data.clone()))
            .ok_or_else(|| AssetReaderError::NotFound(path.to_path_buf()))
    }

    async fn read_meta<'a>(&'a self, path: &'a Path) -> Result<VecReader, AssetReaderError> {
        Err(AssetReaderError::NotFound(path.to_path_buf()))
    }

    async fn is_directory<'a>(&'a self, path: &'a Path) -> Result<bool, AssetReaderError> {
        Ok(self.directories.contains_key(path))
    }

    async fn read_directory<'a>(
        &'a self,
        path: &'a Path,
    ) -> Result<Box<PathStream>, AssetReaderError> {
        let entries = self
            .directories
            .get(path)
            .ok_or_else(|| AssetReaderError::NotFound(path.to_path_buf()))?
            .clone();

        let stream = futures_lite::stream::iter(entries.into_iter());
        Ok(Box::new(stream))
    }
}
