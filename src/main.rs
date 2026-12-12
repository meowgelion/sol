// sol ui — a visual bot maker for the sol discord framework.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
// slint generates types named after the .slint components, which are snake_case here
#![allow(non_camel_case_types)]

slint::include_modules!();

fn main() -> Result<(), slint::PlatformError> {
    let ui = app_window::new()?;
    ui.run()
}
