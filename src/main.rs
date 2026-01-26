#![cfg_attr(not(feature = "dev"), windows_subsystem = "windows")]

use bevy::{
    log::{Level, LogPlugin},
    prelude::*,
    window::{PresentMode, WindowMode},
};

mod assets;
mod consts;
mod game;
mod log;
mod panic_handler;

fn main() -> AppExit {
    panic_handler::set_panic_handler();
    let mut app = App::new();

    if cfg!(feature = "profile") {
        app.add_plugins(LogPlugin::default());
    } else {
        app.add_plugins(LogPlugin {
            level: Level::TRACE,
            custom_layer: log::custom_layer,
            fmt_layer: log::fmt_layer,
            ..default()
        });
    }

    info!("Game Version: {}", consts::VERSION.to_string());

    if let Err(error) = assets::datapack::load_resource_packs(&mut app) {
        panic!("{}", error);
    }

    app.add_plugins(
        DefaultPlugins
            .set(WindowPlugin {
                primary_window: Some(Window {
                    mode: WindowMode::BorderlessFullscreen(MonitorSelection::Primary),
                    present_mode: PresentMode::AutoVsync,
                    ..default()
                }),
                ..default()
            })
            .build()
            .disable::<LogPlugin>(),
    )
    .add_plugins(assets::AssetLoaderPlugin)
    .add_plugins(game::GamePlugin)
    .add_plugins(game::GamePlugin)
    .run()
}
