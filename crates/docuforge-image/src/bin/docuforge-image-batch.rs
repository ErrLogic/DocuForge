use std::{
    env,
    path::{Path, PathBuf},
    process::ExitCode,
};

use docuforge_image::{Conversion, Format, convert_batch};

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let [folder, format, inputs @ ..] = args.as_slice() else {
        return usage();
    };
    let Some(format) = format
        .to_str()
        .and_then(|value| value.parse::<Format>().ok())
    else {
        return usage();
    };
    let inputs: Vec<PathBuf> = inputs.iter().map(PathBuf::from).collect();
    let settings = Conversion {
        format,
        size: None,
        jpeg_quality: 85,
    };
    let batch = match convert_batch(&inputs, Path::new(folder), settings) {
        Ok(batch) => batch,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    if let Some(folder) = batch.directory {
        println!("Output: {}", folder.display());
    }
    let mut successful = true;
    for item in batch.items {
        match item.result {
            Ok((name, _)) => println!("{} -> {name}", item.input.display()),
            Err(error) => {
                eprintln!("{error}");
                successful = false;
            }
        }
    }
    if successful {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn usage() -> ExitCode {
    eprintln!(
        "Usage: docuforge-image-batch OUTPUT_DIRECTORY png|jpg|webp|bmp|gif INPUT [INPUT ...]"
    );
    ExitCode::FAILURE
}
