#![feature(push_mut)]

use bevy::{
    prelude::*,
    window::{PresentMode, WindowMode},
};

mod assets;
mod consts;
mod panic_handler;

use assets::datapack::load_resource_packs;

use crate::panic_handler::set_panic_handler;

fn main() -> AppExit {
    set_panic_handler();

    let mut app = App::new();

    if let Err(error) = load_resource_packs(&mut app) {
        panic!("{}", error);
    }

    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            mode: WindowMode::BorderlessFullscreen(MonitorSelection::Primary),
            present_mode: PresentMode::AutoVsync,
            ..default()
        }),
        ..default()
    }));

    app.add_plugins(assets::AssetLoaderPlugin).run()
}
