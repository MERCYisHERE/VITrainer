//! Prepare showroom thumbnails from the player's local game archives.
#[path = "../showroom/mod.rs"]
mod showroom;

use std::{fs, io, path::{Path, PathBuf}};

fn run(game: &Path, output: &Path) -> io::Result<usize> {
    let directory = showroom::cache_dir(game, output)?;
    let count = showroom::prepare(game, &directory)?;
    let active = output.join("active.txt");
    let pending = output.join(format!("active-{}.tmp", std::process::id()));
    let name = directory.file_name().ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "cache directory has no name"))?;
    fs::write(&pending, name.to_string_lossy().as_bytes())?;
    fs::rename(pending, active)?;
    Ok(count)
}

fn main() {
    let mut args = std::env::args_os().skip(1);
    let (Some(game), Some(output), None) = (args.next(), args.next(), args.next()) else {
        eprintln!("Usage: VITrainer-Showroom.exe <game directory> <output directory>");
        std::process::exit(2);
    };
    match run(&PathBuf::from(game), &PathBuf::from(output)) {
        Ok(count) => println!("{count} vehicle showroom images are ready."),
        Err(error) => {
            eprintln!("Showroom: {error}");
            std::process::exit(1);
        }
    }
}
