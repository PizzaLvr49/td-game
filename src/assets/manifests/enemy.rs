use crate::assets::{ProcessedAsset, RawAssetType};
use crate::define_asset;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use leafwing_manifest::identifier::Id;
use leafwing_manifest::manifest::Manifest;
use serde::Deserialize;

define_asset! {
    RawEnemy {
        id: String,
        speed: f32,
        health: f32,
        sprite_path: String,
    }
    Enemy {
        id: String,
        speed: f32,
        health: f32,
        sprite: Handle<Image>,
    }
    extension = "enemy.ron",
    folder_path = "enemies",

    fn convert(raw, asset_server) -> Self {
        Self {
            sprite: asset_server.load(&raw.sprite_path),
            id: raw.id,
            speed: raw.speed,
            health: raw.health,
        }
    }
}
