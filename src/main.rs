use bevy::{
    prelude::*,
    window::{PresentMode, WindowMode},
};

mod assets;
mod panic_handler;

fn main() -> AppExit {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                mode: WindowMode::BorderlessFullscreen(MonitorSelection::Primary),
                present_mode: PresentMode::AutoVsync,
                ..default()
            }),
            ..default()
        }))
        .add_plugins(panic_handler::PanicHandlerPlugin)
        .add_plugins(assets::AssetLoaderPlugin)
        .run()
}
