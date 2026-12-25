//! Time Magic Wand on a long strip.
//!
//!   CARGO_TARGET_DIR=/tmp/target cargo run --release --locked --example magic_wand_bench

use image::{Rgb, RgbImage};
use std::time::Instant;
use zato_pereveli_studio_lib::cleaner::{magic_wand, MagicWand};

fn main() {
    let image = RgbImage::from_fn(800, 24_000, |x, y| {
        let v = ((x / 8 + y / 8) % 2) as u8 * 20 + 100;
        Rgb([v, v, v])
    });
    for contiguous in [false, true] {
        let started = Instant::now();
        let mask = magic_wand(
            &image,
            &MagicWand {
                seed: (400, 12_000),
                tolerance: 32,
                contiguous,
            },
        )
        .unwrap();
        let selected = mask.as_slice().iter().filter(|value| **value != 0).count();
        println!(
            "contiguous={contiguous:<5} {:>8.2} ms  selected={selected}",
            started.elapsed().as_secs_f64() * 1000.0
        );
    }
}
