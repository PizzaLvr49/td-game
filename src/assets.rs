use bevy::asset::{AssetLoader, LoadContext};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy_asset_loader::prelude::*;
use serde::Deserialize;
use thiserror::Error;

pub struct AssetLoaderPlugin;

impl Plugin for AssetLoaderPlugin {
    fn build(&self, app: &mut App) {
        app.init_state::<AssetLoadingState>()
            .init_asset::<RawTowerData>()
            .init_asset_loader::<RawTowerDataLoader>()
            .add_loading_state(
                LoadingState::new(AssetLoadingState::Loading)
                    .continue_to_state(AssetLoadingState::Loaded)
                    .load_collection::<GameAssets>(),
            )
            .add_systems(OnEnter(AssetLoadingState::Loaded), testing_system);
    }
}

fn testing_system(assets: Res<GameAssets>, tower_assets: Res<Assets<RawTowerData>>) {
    info!("Loaded towers:");
    for (key, handle) in &assets.towers {
        if let Some(tower_data) = tower_assets.get(handle) {
            info!("{key}: {tower_data:?}");
        } else {
            warn!("{key}: Handle exists but asset not loaded yet");
        }
    }
}

#[derive(Asset, TypePath, Debug, Deserialize)]
struct RawTowerData {
    name: String,
}

#[derive(Default, TypePath)]
struct RawTowerDataLoader;

#[derive(Debug, Error)]
enum TowerLoaderError {
    #[error("Could not load asset: {0}")]
    Io(#[from] std::io::Error),
    #[error("Could not parse RON: {0}")]
    RonError(#[from] ron::error::SpannedError),
}

impl AssetLoader for RawTowerDataLoader {
    type Asset = RawTowerData;
    type Settings = ();
    type Error = TowerLoaderError;

    async fn load(
        &self,
        reader: &mut dyn bevy::asset::io::Reader,
        _settings: &Self::Settings,
        _load_context: &mut LoadContext<'_>,
    ) -> Result<Self::Asset, Self::Error> {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).await?;
        let options = ron::Options::default().with_default_extension(
            ron::extensions::Extensions::UNWRAP_NEWTYPES
                | ron::extensions::Extensions::UNWRAP_VARIANT_NEWTYPES
                | ron::extensions::Extensions::IMPLICIT_SOME,
        );
        let tower_data = options.from_bytes(&bytes)?;
        Ok(tower_data)
    }

    fn extensions(&self) -> &[&str] {
        &["tower.ron"]
    }
}

#[derive(AssetCollection, Resource, Debug)]
struct GameAssets {
    #[asset(path = "towers", collection(typed, mapped))]
    towers: HashMap<String, Handle<RawTowerData>>,
}

#[derive(States, Default, Debug, Hash, PartialEq, Eq, Clone, Copy)]
pub enum AssetLoadingState {
    #[default]
    Loading,
    Loaded,
}
