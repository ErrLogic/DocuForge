use std::{env, path::Path, process::ExitCode};

use docuforge_pdf::PageImageFormat;

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let [input, output, page, options @ ..] = args.as_slice() else {
        eprintln!("Usage: docuforge-render INPUT.pdf OUTPUT PAGE|--all [--jpeg]");
        return ExitCode::FAILURE;
    };
    let format = match options {
        [] => PageImageFormat::Png,
        [option] if option == "--jpeg" => PageImageFormat::Jpeg,
        _ => {
            eprintln!("The only optional format flag is --jpeg.");
            return ExitCode::FAILURE;
        }
    };
    if page == "--all" {
        return match docuforge_pdf::export_all_page_images(
            Path::new(input),
            Path::new(output),
            format,
        ) {
            Ok(result) => {
                println!(
                    "Saved {} images to {}.",
                    result.pages,
                    result.directory.display()
                );
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("{error}");
                ExitCode::FAILURE
            }
        };
    }
    let Some(page) = page.to_str().and_then(|value| value.parse::<u32>().ok()) else {
        eprintln!("The page number must be a positive integer.");
        return ExitCode::FAILURE;
    };
    match docuforge_pdf::export_page_image(Path::new(input), page, Path::new(output), format) {
        Ok(()) => {
            println!("Saved page {page} as {}.", format.label());
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
