use bevy::prelude::*;
use bevy_prototype_lyon::plugin::ShapePlugin;

mod path;

pub struct GamePlugin;

impl Plugin for GamePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(ShapePlugin)
            .add_systems(Startup, (path::setup_path).chain());
    }
}
