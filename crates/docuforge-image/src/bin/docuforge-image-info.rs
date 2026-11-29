use std::{env, path::Path, process::ExitCode};

fn main() -> ExitCode {
    let mut args = env::args_os().skip(1);
    let Some(input) = args.next().filter(|_| args.next().is_none()) else {
        eprintln!("Usage: docuforge-image-info INPUT");
        return ExitCode::FAILURE;
    };
    let metadata = match docuforge_image::inspect(Path::new(&input)) {
        Ok(value) => value,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    println!("Format: {:?}", metadata.format);
    println!(
        "Dimensions: {} × {}",
        metadata.dimensions.width, metadata.dimensions.height
    );
    println!("Size: {} bytes", metadata.bytes);
    println!("Alpha channel: {}", metadata.has_alpha);
    println!("EXIF metadata: {}", metadata.has_exif);
    println!("Orientation: {}", metadata.orientation);
    println!("ICC profile: {}", metadata.has_icc);
    ExitCode::SUCCESS
}
