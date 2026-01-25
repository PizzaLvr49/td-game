use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use leafwing_manifest::identifier::Id;
use leafwing_manifest::manifest::Manifest;
use serde::{Deserialize, Serialize};

use crate::assets::{FromRawManifest, ProcessedAsset, RawAssetType, RawManifestType};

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

impl RawAssetType for RawTower {
    const EXTENSION: &'static str = "tower.ron";

    fn id(&self) -> &str {
        &self.id
    }
}

impl ProcessedAsset for Tower {
    type Raw = RawTower;
    type Manifest = TowerManifest;
    type RawManifest = RawTowerManifest;

    const FOLDER_NAME: &'static str = "towers";

    fn from_raw(raw: RawTower, asset_server: &AssetServer) -> Self {
        Tower {
            id: raw.id.clone(),
            name: raw.name,
            sprite: asset_server.load(&raw.sprite_path),
        }
    }
}

impl RawManifestType<Tower> for RawTowerManifest {
    fn new(items: HashMap<String, RawTower>) -> Self {
        RawTowerManifest { towers: items }
    }
}

impl FromRawManifest<Tower> for TowerManifest {
    fn from_raw_manifest(
        raw_manifest: RawTowerManifest,
        world: &mut World,
    ) -> Result<Self, std::convert::Infallible> {
        let asset_server = world.resource::<AssetServer>();

        let towers: HashMap<_, _> = raw_manifest
            .towers
            .into_iter()
            .map(|(_filename, raw_tower)| {
                let tower = Tower::from_raw(raw_tower.clone(), asset_server);
                let id = Id::from_name(&raw_tower.id);
                (id, tower)
            })
            .collect();

        Ok(TowerManifest { towers })
    }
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
        FromRawManifest::from_raw_manifest(raw_manifest, world)
    }
}
