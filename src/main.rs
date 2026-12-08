// Release builds open without a console window behind the app.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() -> Result<(), winit::error::EventLoopError> {
    env_logger::init();
    pc_pressure::run()
}
