use std::{env, path::Path, process::ExitCode};

use docuforge_image::{Conversion, Format, convert};

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let [input, output, format, settings @ ..] = args.as_slice() else {
        return usage();
    };
    let Some(format) = format
        .to_str()
        .and_then(|value| value.parse::<Format>().ok())
    else {
        return usage();
    };
    let parsed = || match settings {
        [] => Some((None, 85)),
        [width, height, quality] => Some((
            Some((
                width.to_str()?.parse().ok()?,
                height.to_str()?.parse().ok()?,
            )),
            quality.to_str()?.parse().ok()?,
        )),
        _ => None,
    };
    let Some((size, jpeg_quality)) = parsed() else {
        return usage();
    };
    match convert(
        Path::new(input),
        Path::new(output),
        Conversion {
            format,
            size,
            jpeg_quality,
        },
    ) {
        Ok(dimensions) => {
            println!("Saved {} × {} pixels.", dimensions.width, dimensions.height);
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn usage() -> ExitCode {
    eprintln!(
        "Usage: docuforge-image-convert INPUT OUTPUT png|jpg|webp|bmp|gif [MAX_WIDTH MAX_HEIGHT JPEG_QUALITY]"
    );
    ExitCode::FAILURE
}
