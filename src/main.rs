use bevy::{
    prelude::*,
    window::{PresentMode, WindowMode},
};

mod assets;
mod consts;
mod panic_handler;

use assets::load_resource_packs;

fn main() -> AppExit {
    let packs = load_resource_packs().expect("Failed to load resource packs");

    let mut app = App::new();

    for (source_id, builder) in packs {
        app.register_asset_source(source_id, builder);
    }

    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            mode: WindowMode::BorderlessFullscreen(MonitorSelection::Primary),
            present_mode: PresentMode::AutoVsync,
            ..default()
        }),
        ..default()
    }));

    app.add_plugins(panic_handler::PanicHandlerPlugin)
        .add_plugins(assets::AssetLoaderPlugin)
        .run()
}
