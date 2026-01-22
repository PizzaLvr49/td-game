use bevy::prelude::*;
use std::panic;

pub struct PanicHandlerPlugin;

impl Plugin for PanicHandlerPlugin {
    fn build(&self, _: &mut App) {
        let old_hook = panic::take_hook();

        panic::set_hook(Box::new(move |panic_info| {
            // Get panic message
            let message = if let Some(s) = panic_info.payload().downcast_ref::<&str>() {
                s.to_string()
            } else if let Some(s) = panic_info.payload().downcast_ref::<String>() {
                s.clone()
            } else {
                "Unknown panic".to_string()
            };

            // Get location info
            let location = if let Some(location) = panic_info.location() {
                format!(
                    "{}:{}:{}",
                    location.file(),
                    location.line(),
                    location.column()
                )
            } else {
                "Unknown location".to_string()
            };

            let full_message = format!(
                "Fatal error occurred!\n\nMessage: {}\nLocation: {}",
                message, location
            );

            // Show error dialog
            rfd::MessageDialog::new()
                .set_title("Application Error")
                .set_description(&full_message)
                .set_level(rfd::MessageLevel::Error)
                .show();

            // Call the old panic hook
            old_hook(panic_info);
        }));
    }
}
