use std::{env, path::Path, process::ExitCode};

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let [input, output, start, end] = args.as_slice() else {
        eprintln!("Usage: docuforge-extract INPUT.pdf OUTPUT.pdf FIRST_PAGE LAST_PAGE");
        return ExitCode::FAILURE;
    };
    let page = |value: &std::ffi::OsStr| value.to_str()?.parse::<u32>().ok();
    let (Some(start), Some(end)) = (page(start), page(end)) else {
        eprintln!("Page numbers must be positive integers.");
        return ExitCode::FAILURE;
    };
    match docuforge_pdf::extract_pages(Path::new(input), start..=end, Path::new(output)) {
        Ok(pages) => {
            println!("Wrote {pages} pages.");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
