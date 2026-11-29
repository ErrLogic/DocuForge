use std::{env, path::Path, process::ExitCode};

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let [input, output, options @ ..] = args.as_slice() else {
        return usage();
    };
    let (input, output) = (Path::new(input), Path::new(output));
    let result = match options {
        [] => docuforge_pdf::compress_pdf(input, output).map_err(|error| error.to_string()),
        [mode, quality] if mode == "--lossy" => {
            let Some(quality) = quality.to_str().and_then(|name| name.parse::<u8>().ok()) else {
                return usage();
            };
            docuforge_pdf::compress_rasterized(input, output, quality)
                .map_err(|error| error.to_string())
        }
        _ => return usage(),
    };
    match result {
        Ok(result) => {
            println!(
                "Original: {} bytes. Saved: {} bytes.",
                result.original_bytes, result.output_bytes
            );
            if result.output_bytes == result.original_bytes {
                println!("No size reduction; saved an unchanged copy.");
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn usage() -> ExitCode {
    eprintln!("Usage: docuforge-compress INPUT.pdf OUTPUT.pdf [--lossy JPEG_QUALITY]");
    ExitCode::FAILURE
}
