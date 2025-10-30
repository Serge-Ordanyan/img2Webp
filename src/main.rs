use clap::Parser;
use image::io::Reader as ImageReader;
use image::DynamicImage;
use rayon::prelude::*;
use std::fs;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;
use webp::Encoder;

/// Simple CLI to convert images to WebP
#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
struct Args {
    /// Input file or directory
    input: PathBuf,

    /// Output directory (default: ./webp)
    #[arg(short, long, default_value = "webp")]
    out: PathBuf,

    /// Quality 0.0-100.0 (default: 90.0)
    #[arg(short, long, default_value_t = 90.0)]
    quality: f32,

    /// Overwrite existing files
    #[arg(short, long, default_value_t = false)]
    force: bool,

    /// Use parallel processing (enabled by default)
    #[arg(long, default_value_t = true)]
    parallel: bool,
}

fn to_rgba8_vec(img: DynamicImage) -> (Vec<u8>, u32, u32) {
    let rgba = img.into_rgba8();
    let (w, h) = rgba.dimensions();
    (rgba.into_raw(), w, h)
}

fn convert_file(path: &Path, out_dir: &Path, quality: f32, force: bool) -> Result<PathBuf, String> {
    let file_stem = path
        .file_stem()
        .ok_or_else(|| format!("Invalid file name: {:?}", path))?
        .to_string_lossy()
        .to_string();

    let out_path = out_dir.join(format!("{}.webp", file_stem));
    if out_path.exists() && !force {
        return Err(format!("Exists (skipped): {:?}", out_path));
    }

    // Read image
    let reader =
        ImageReader::open(path).map_err(|e| format!("Open error {}: {}", path.display(), e))?;
    let dyn_img = reader
        .with_guessed_format()
        .map_err(|e| format!("Guess format error {}: {}", path.display(), e))?
        .decode()
        .map_err(|e| format!("Decode error {}: {}", path.display(), e))?;

    let (rgba_raw, w, h) = to_rgba8_vec(dyn_img);

    // Encode to webp
    let encoder = Encoder::from_rgba(&rgba_raw, w, h);
    let webp_data = encoder.encode(quality);

    // write file
    fs::create_dir_all(out_dir).map_err(|e| format!("Failed to create out dir: {}", e))?;
    fs::write(&out_path, webp_data.as_ref())
        .map_err(|e| format!("Write error {:?}: {}", out_path, e))?;

    Ok(out_path)
}

fn collect_input_files(input: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    if input.is_file() {
        files.push(input.to_path_buf());
    } else if input.is_dir() {
        for entry in WalkDir::new(input)
            .follow_links(true)
            .into_iter()
            .filter_map(|e| e.ok())
            .filter(|e| e.path().is_file())
        {
            // Accept common image extensions
            if let Some(ext) = entry.path().extension().and_then(|s| s.to_str()) {
                let ext = ext.to_lowercase();
                if matches!(
                    ext.as_str(),
                    "jpg" | "jpeg" | "png" | "bmp" | "gif" | "tiff" | "webp"
                ) {
                    files.push(entry.path().to_path_buf());
                }
            }
        }
    }
    files
}

fn main() {
    let args = Args::parse();

    let files = collect_input_files(&args.input);
    if files.is_empty() {
        eprintln!("No supported image files found in {:?}", args.input);
        std::process::exit(1);
    }

    println!("Found {} files. Output dir: {:?}", files.len(), args.out);
    fs::create_dir_all(&args.out).expect("Failed to create output directory");

    let convert = |path: &Path| -> Result<PathBuf, String> {
        match convert_file(path, &args.out, args.quality, args.force) {
            Ok(p) => {
                println!("Converted: {} -> {}", path.display(), p.display());
                Ok(p)
            }
            Err(e) => {
                eprintln!("Error: {}", e);
                Err(e)
            }
        }
    };

    if args.parallel {
        files.par_iter().for_each(|p| {
            let _ = convert(p);
        });
    } else {
        for p in files {
            let _ = convert(&p);
        }
    }

    println!("Done.");
}
