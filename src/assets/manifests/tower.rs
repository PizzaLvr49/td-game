use crate::assets::{ProcessedAsset, RawAssetType};
use crate::define_asset;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use leafwing_manifest::identifier::Id;
use leafwing_manifest::manifest::Manifest;
use serde::{Deserialize, Serialize};

define_asset! {
    RawTower {
        id: String,
        name: String,
        sprite_path: String,
    }
    Tower {

        id: String,
        name: String,
        sprite: Handle<Image>,
    }
    extension = "tower.ron",
    folder_path = "towers",

    fn convert(raw, asset_server) -> Self {
        Self {
            id: raw.id,
            name: raw.name,
            sprite: asset_server.load(&raw.sprite_path),
        }
    }
}
