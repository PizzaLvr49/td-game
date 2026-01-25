use std::path::PathBuf;

use bevy::asset::{AssetLoader, LoadContext, LoadState, LoadedFolder};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use leafwing_manifest::identifier::Id;
use leafwing_manifest::manifest::Manifest;
use serde::{Deserialize, Serialize};
use thiserror::Error;

pub mod datapack;
pub mod validate;
pub mod zip_reader;

use datapack::LoadedPacks;

pub struct AssetLoaderPlugin;

impl Plugin for AssetLoaderPlugin {
    fn build(&self, app: &mut App) {
        app.init_state::<AssetLoadingState>()
            .init_asset::<RawTower>()
            .init_asset_loader::<RawTowerLoader>()
            .add_systems(OnEnter(AssetLoadingState::Loading), load_towers)
            .add_systems(
                Update,
                process_towers.run_if(in_state(AssetLoadingState::Processing)),
            );
    }
}

#[derive(Debug, Clone)]
pub struct Tower {
    pub id: String,
    pub name: String,
    pub sprite: Handle<Image>,
}

#[derive(Asset, TypePath, Debug, Serialize, Deserialize, Clone)]
pub struct RawTower {
    pub id: String,
    pub name: String,
    pub sprite_path: String,
}

#[derive(Debug, Resource)]
pub struct TowerManifest {
    pub towers: HashMap<Id<Tower>, Tower>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Asset, TypePath)]
pub struct RawTowerManifest {
    pub towers: HashMap<String, RawTower>,
}

impl Manifest for TowerManifest {
    type Item = Tower;
    type RawItem = RawTower;
    type RawManifest = RawTowerManifest;
    type ConversionError = std::convert::Infallible;

    const FORMAT: leafwing_manifest::manifest::ManifestFormat =
        leafwing_manifest::manifest::ManifestFormat::Custom;

    fn get(&self, id: Id<Tower>) -> Option<&Self::Item> {
        self.towers.get(&id)
    }

    fn from_raw_manifest(
        raw_manifest: Self::RawManifest,
        world: &mut World,
    ) -> Result<Self, Self::ConversionError> {
        let asset_server = world.resource::<AssetServer>();

        let towers: HashMap<_, _> = raw_manifest
            .towers
            .into_iter()
            .map(|(_filename, raw_tower)| {
                let sprite_handle = asset_server.load(PathBuf::from(&raw_tower.sprite_path));

                if let LoadState::Failed(_) = asset_server.get_load_state(&sprite_handle).unwrap() {
                    panic!(
                        "Failed to load sprite for tower '{}': {}",
                        raw_tower.id, raw_tower.sprite_path
                    );
                }

                let tower = Tower {
                    id: raw_tower.id.clone(),
                    name: raw_tower.name.clone(),
                    sprite: sprite_handle,
                };

                let id = Id::from_name(&raw_tower.id);
                (id, tower)
            })
            .collect();

        Ok(TowerManifest { towers })
    }
}
#[derive(Default, TypePath)]
struct RawTowerLoader;

#[derive(Debug, Error)]
enum TowerLoaderError {
    #[error("Could not load asset: {0}")]
    Io(#[from] std::io::Error),
    #[error("Could not parse RON: {0}")]
    RonError(#[from] ron::error::SpannedError),
    #[error("Could not parse tower ID")]
    InvalidId,
}

impl AssetLoader for RawTowerLoader {
    type Asset = RawTower;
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

        let tower_data: RawTower = options.from_bytes(&bytes)?;

        if !validate::is_valid_asset_id(&tower_data.id) {
            return Err(TowerLoaderError::InvalidId);
        }

        Ok(tower_data)
    }

    fn extensions(&self) -> &[&str] {
        &["tower.ron"]
    }
}

#[derive(States, Default, Debug, Hash, PartialEq, Eq, Clone, Copy)]
pub enum AssetLoadingState {
    #[default]
    Loading,
    Processing,
    Ready,
}

#[derive(Resource)]
struct TowerFoldersLoading(Vec<Handle<LoadedFolder>>);

fn load_towers(
    datapacks: Res<LoadedPacks>,
    asset_server: Res<AssetServer>,
    mut commands: Commands,
    mut asset_loading_state: ResMut<NextState<AssetLoadingState>>,
) {
    let folder_handles: Vec<_> = datapacks
        .0
        .iter()
        .map(|dp| {
            let path = if dp.id == "default" {
                "data/towers".to_string()
            } else {
                format!("{}://data/towers", dp.id)
            };
            asset_server.load_folder(path)
        })
        .collect();

    commands.insert_resource(TowerFoldersLoading(folder_handles));
    asset_loading_state.set(AssetLoadingState::Processing);
}

fn process_towers(
    folders: Res<Assets<LoadedFolder>>,
    raw_towers: Res<Assets<RawTower>>,
    tower_folders: Option<Res<TowerFoldersLoading>>,
    mut asset_loading_state: ResMut<NextState<AssetLoadingState>>,
    mut commands: Commands,
) {
    let Some(tower_folders) = tower_folders else {
        return;
    };

    let all_loaded = tower_folders
        .0
        .iter()
        .all(|handle| folders.get(handle).is_some());

    if !all_loaded {
        return;
    }

    let raw_manifest = RawTowerManifest {
        towers: tower_folders
            .0
            .iter()
            .filter_map(|handle| folders.get(handle))
            .flat_map(|folder| folder.handles.iter().cloned())
            .map(|h| {
                let typed = h.typed();
                raw_towers.get(&typed).unwrap()
            })
            .map(|tower| (tower.id.to_owned(), tower.clone()))
            .collect(),
    };

    commands.queue(|world: &mut World| {
        let manifest = TowerManifest::from_raw_manifest(raw_manifest, world).unwrap();
        world.insert_resource(manifest);
    });

    commands.remove_resource::<TowerFoldersLoading>();
    asset_loading_state.set(AssetLoadingState::Ready);
}
