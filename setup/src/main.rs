#![windows_subsystem = "windows"]

mod host;
mod ui;

fn main() -> windows::core::Result<()> {
    ui::run()
}
