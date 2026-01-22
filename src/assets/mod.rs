use std::path::PathBuf;

use bevy::asset::{AssetLoader, LoadContext};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy_asset_loader::prelude::*;
use leafwing_manifest::identifier::Id;
use leafwing_manifest::manifest::Manifest;
use serde::{Deserialize, Serialize};
use thiserror::Error;

mod datapack;

pub struct AssetLoaderPlugin;

impl Plugin for AssetLoaderPlugin {
    fn build(&self, app: &mut App) {
        app.init_state::<AssetLoadingState>()
            .init_asset::<RawTower>()
            .init_asset_loader::<RawTowerLoader>()
            .add_loading_state(
                LoadingState::new(AssetLoadingState::Loading)
                    .continue_to_state(AssetLoadingState::Processing)
                    .load_collection::<GameAssets>(),
            )
            .add_systems(OnEnter(AssetLoadingState::Processing), process_towers)
            .add_systems(OnEnter(AssetLoadingState::Ready), testing_system);
    }
}

fn process_towers(
    mut commands: Commands,
    assets: Res<GameAssets>,
    tower_assets: Res<Assets<RawTower>>,
    mut next_state: ResMut<NextState<AssetLoadingState>>,
) {
    let mut towers = HashMap::new();

    for (key, handle) in &assets.towers {
        if let Some(raw_tower) = tower_assets.get(handle) {
            towers.insert(key.clone(), raw_tower.clone());
        } else {
            warn!("Tower asset not loaded: {}", key);
            next_state.set(AssetLoadingState::Failed);
            return;
        }
    }

    let raw_manifest = RawTowerManifest { towers };

    commands.queue(|world: &mut World| {
        match TowerManifest::from_raw_manifest(raw_manifest, world) {
            Ok(manifest) => {
                world.insert_resource(manifest);
                world
                    .resource_mut::<NextState<AssetLoadingState>>()
                    .set(AssetLoadingState::Ready);
            }
            Err(_) => {
                world
                    .resource_mut::<NextState<AssetLoadingState>>()
                    .set(AssetLoadingState::Failed);
            }
        }
    });
}

fn testing_system(manifest: Res<TowerManifest>) {
    let tower = manifest.get_by_name("Basic Tower");

    info!("{tower:#?}")
}

#[derive(Debug, Clone)]
pub struct Tower {
    pub name: String,
    pub damage: f32,
    pub range: f32,
    pub fire_rate: f32,
    pub cost: u32,
    pub sprite: Handle<Image>,
}

#[derive(Asset, TypePath, Debug, Serialize, Deserialize, Clone)]
pub struct RawTower {
    pub id: String,
    pub name: String,
    pub damage: f32,
    pub range: f32,
    pub fire_rate: f32,
    pub cost: u32,
    pub sprite_path: PathBuf,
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

    fn get_by_name(&self, name: impl std::borrow::Borrow<str>) -> Option<&Self::Item> {
        let name = name.borrow();
        self.towers
            .iter()
            .find(|(_, tower)| tower.name == name)
            .map(|(_, tower)| tower)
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
                let sprite_handle = asset_server.load(raw_tower.sprite_path);

                let tower = Tower {
                    name: raw_tower.name.clone(),
                    damage: raw_tower.damage,
                    range: raw_tower.range,
                    fire_rate: raw_tower.fire_rate,
                    cost: raw_tower.cost,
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
    towers: HashMap<String, Handle<RawTower>>,
}

#[derive(States, Default, Debug, Hash, PartialEq, Eq, Clone, Copy)]
pub enum AssetLoadingState {
    #[default]
    Loading,
    Processing,
    Ready,
    Failed,
}
