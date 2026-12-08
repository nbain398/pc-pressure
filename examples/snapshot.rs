//! Saves a PNG of every screen into `snapshots/` (or the folder given as the first
//! argument), rendered without a window. Works with a software GPU, so it runs in CI.
//!
//! ```sh
//! cargo run --release --example snapshot
//! ```

use std::fs::File;
use std::io::BufWriter;
use std::path::PathBuf;

const WIDTH: u32 = 1280;
const HEIGHT: u32 = 720;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    env_logger::init();
    let out = std::env::args()
        .nth(1)
        .map_or_else(|| PathBuf::from("snapshots"), PathBuf::from);
    std::fs::create_dir_all(&out)?;

    for shot in pc_pressure::snapshot::render_all(WIDTH, HEIGHT)? {
        let path = out.join(format!("{}.png", shot.name));
        let mut encoder = png::Encoder::new(BufWriter::new(File::create(&path)?), WIDTH, HEIGHT);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.write_header()?.write_image_data(&shot.pixels)?;
        println!("{}", path.display());
    }
    Ok(())
}
