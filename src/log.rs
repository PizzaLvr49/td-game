use bevy::{
    log::{BoxedLayer, tracing_subscriber::Layer},
    prelude::*,
};
use chrono::Local;
use flate2::{Compression, write::GzEncoder};
use std::{fs, fs::File, path::Path, sync::OnceLock};
use tracing_appender::{non_blocking, non_blocking::WorkerGuard};

static LOG_GUARD: OnceLock<WorkerGuard> = OnceLock::new();

fn rotate_logs() -> std::io::Result<()> {
    let latest_path = Path::new("logs/latest.log");

    if latest_path.exists() {
        fs::create_dir_all("logs")?;
        let timestamp = Local::now().format("%Y-%m-%d_%H-%M-%S");
        let archive_path = format!("logs/{}.log.gz", timestamp);

        let mut src_file = File::open(latest_path)?;
        let mut dest_file = GzEncoder::new(File::create(&archive_path)?, Compression::default());
        std::io::copy(&mut src_file, &mut dest_file)?;
        dest_file.finish()?;

        fs::write(latest_path, b"")?;
    } else {
        fs::create_dir_all("logs")?;
    }

    Ok(())
}

pub fn custom_layer(_app: &mut App) -> Option<BoxedLayer> {
    rotate_logs().expect("Failed to rotate logs");

    let file_appender = File::create("logs/latest.log").expect("Failed to create latest.log");
    let (non_blocking, guard) = non_blocking(file_appender);
    let _ = LOG_GUARD.set(guard);

    Some(
        bevy::log::tracing_subscriber::fmt::layer()
            .with_writer(non_blocking)
            .with_ansi(false)
            .with_file(true)
            .with_line_number(true)
            .boxed(),
    )
}
