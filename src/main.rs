#![cfg_attr(not(feature = "dev"), windows_subsystem = "windows")]

use bevy::{
    log::LogPlugin,
    prelude::*,
    window::{PresentMode, WindowMode},
};

use std::sync::OnceLock;
use tracing_appender::{non_blocking::WorkerGuard, rolling};

use bevy::log::{BoxedLayer, tracing_subscriber::Layer};

static LOG_GUARD: OnceLock<WorkerGuard> = OnceLock::new();

fn custom_layer(_app: &mut App) -> Option<BoxedLayer> {
    let file_appender = rolling::daily("logs", "app.log");
    let (non_blocking, guard) = tracing_appender::non_blocking(file_appender);
    let _ = LOG_GUARD.set(guard);
    Some(
        bevy::log::tracing_subscriber::fmt::layer()
            .with_writer(non_blocking)
            .with_file(true)
            .with_line_number(true)
            .boxed(),
    )
}

mod assets;
mod consts;
mod panic_handler;

use assets::datapack::load_resource_packs;

use crate::panic_handler::set_panic_handler;

fn main() -> AppExit {
    set_panic_handler();

    let mut app = App::new();
    app.add_plugins(LogPlugin {
        custom_layer,
        ..default()
    });

    if let Err(error) = load_resource_packs(&mut app) {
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
    );

    app.add_plugins(assets::AssetLoaderPlugin).run()
}
