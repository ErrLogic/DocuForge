use std::{
    env,
    fs::{self, File},
    io::{self, Cursor, Read, Write},
    path::{Path, PathBuf},
    process::Stdio,
    thread,
    time::{Duration, Instant},
};

use process_wrap::std::CommandWrap;
use url::Url;
use zip::ZipArchive;

use crate::{DocumentError, publish_pdf};

const SOURCE_LIMIT: u64 = 32 * 1024 * 1024;
const EXPANSION_LIMIT: u64 = 128 * 1024 * 1024;
const OUTPUT_LIMIT: u64 = 64 * 1024 * 1024;
const TIMEOUT: Duration = Duration::from_secs(45);

const PROFILE_SETTINGS: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<oor:items xmlns:oor="http://openoffice.org/2001/registry">
 <item oor:path="/org.openoffice.Office.Common/Security/Scripting">
  <prop oor:name="MacroSecurityLevel" oor:op="fuse"><value>3</value></prop>
 </item>
 <item oor:path="/org.openoffice.Office.Writer/Content/Update">
  <prop oor:name="Link" oor:op="fuse"><value>2</value></prop>
  <prop oor:name="Field" oor:op="fuse"><value>false</value></prop>
  <prop oor:name="Chart" oor:op="fuse"><value>false</value></prop>
 </item>
</oor:items>"#;

/// Convert DOC, DOCX, or ODT using an installed LibreOffice Writer.
///
/// LibreOffice runs with an isolated profile and a 45-second timeout.
pub fn office_to_pdf(input: &Path, output: &Path) -> Result<usize, DocumentError> {
    let invalid = |reason| DocumentError::Input {
        path: input.to_path_buf(),
        reason,
    };
    let extension = input
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let metadata = fs::symlink_metadata(input).map_err(|error| invalid(error.to_string()))?;
    if !metadata.is_file() || metadata.len() > SOURCE_LIMIT {
        return Err(invalid(
            "expected a regular office document up to 32 MiB".into(),
        ));
    }
    let mut bytes = Vec::new();
    File::open(input)
        .and_then(|file| file.take(SOURCE_LIMIT + 1).read_to_end(&mut bytes))
        .map_err(|error| invalid(error.to_string()))?;
    if bytes.len() as u64 > SOURCE_LIMIT {
        return Err(invalid("the document exceeds 32 MiB".into()));
    }
    validate_office(&bytes, &extension).map_err(invalid)?;

    let fail = |error: io::Error| DocumentError::Office(error.to_string());
    let working = tempfile::tempdir().map_err(fail)?;
    let profile = working.path().join("profile");
    fs::create_dir_all(profile.join("user")).map_err(fail)?;
    fs::write(
        profile.join("user/registrymodifications.xcu"),
        PROFILE_SETTINGS,
    )
    .map_err(fail)?;
    let profile_url = Url::from_directory_path(&profile).map_err(|_| {
        DocumentError::Office("could not resolve the temporary profile path".into())
    })?;
    let staged = working.path().join(format!("source.{extension}"));
    fs::write(&staged, bytes).map_err(fail)?;
    let pdf = working.path().join("source.pdf");
    let executable = libreoffice_path()?;
    run_converter(&executable, working.path(), &profile_url, &staged, TIMEOUT)?;

    let metadata = fs::symlink_metadata(&pdf)
        .map_err(|_| DocumentError::Office("the converter did not create a PDF".into()))?;
    if !metadata.is_file() || metadata.len() > OUTPUT_LIMIT {
        return Err(DocumentError::Office(
            "converter output is not a regular PDF under 64 MiB".into(),
        ));
    }
    let mut bytes = Vec::new();
    File::open(pdf)
        .and_then(|file| file.take(OUTPUT_LIMIT + 1).read_to_end(&mut bytes))
        .map_err(fail)?;
    if !bytes.starts_with(b"%PDF-") || bytes.len() as u64 > OUTPUT_LIMIT {
        return Err(DocumentError::Office(
            "generated file is not a supported PDF".into(),
        ));
    }
    let document = lopdf::Document::load_mem(&bytes)?;
    let pages = document.page_iter().count();
    if pages == 0 || document.is_encrypted() {
        return Err(DocumentError::Office(
            "the generated PDF is empty or encrypted".into(),
        ));
    }
    publish_pdf(output, |file| file.write_all(&bytes))?;
    Ok(pages)
}

fn validate_office(bytes: &[u8], extension: &str) -> Result<(), String> {
    match extension {
        "doc" => {
            let mut file =
                cfb::CompoundFile::open(Cursor::new(bytes)).map_err(|error| error.to_string())?;
            if file.walk().any(|entry| {
                let name = entry.name();
                name.eq_ignore_ascii_case("VBA") || name.eq_ignore_ascii_case("Macros")
            }) {
                return Err("macro-enabled Word documents are unsupported".into());
            }
            let mut header = [0; 12];
            file.open_stream("/WordDocument")
                .and_then(|mut stream| stream.read_exact(&mut header))
                .map_err(|error| error.to_string())?;
            if header[..2] != [0xec, 0xa5]
                || u16::from_le_bytes([header[10], header[11]]) & 0x8100 != 0
            {
                return Err("invalid or encrypted Word document".into());
            }
        }
        "docx" | "odt" => {
            if !bytes.starts_with(b"PK\x03\x04") {
                return Err("missing office ZIP signature".into());
            }
            let mut archive =
                ZipArchive::new(Cursor::new(bytes)).map_err(|error| error.to_string())?;
            if archive.len() > 2048 {
                return Err("office archive contains too many entries".into());
            }
            let mut seen = std::collections::HashSet::new();
            let mut expanded = 0u64;
            for index in 0..archive.len() {
                let entry = archive.by_index(index).map_err(|error| error.to_string())?;
                let name = entry
                    .name()
                    .map_err(|error| error.to_string())?
                    .to_ascii_lowercase();
                expanded = expanded.saturating_add(entry.size());
                if expanded > EXPANSION_LIMIT
                    || entry.enclosed_name().is_none()
                    || !seen.insert(name.clone())
                {
                    return Err("office archive exceeds limits or contains invalid paths".into());
                }
                if name.ends_with("/vbaproject.bin")
                    || name.starts_with("basic/")
                    || name.starts_with("scripts/")
                {
                    return Err("macro-enabled documents are unsupported".into());
                }
            }
            if extension == "docx" {
                if !seen.contains("[content_types].xml") || !seen.contains("word/document.xml") {
                    return Err("archive does not contain a Word document".into());
                }
            } else {
                let mut mime = Vec::new();
                archive
                    .by_name("mimetype")
                    .map_err(|error| error.to_string())?
                    .take(128)
                    .read_to_end(&mut mime)
                    .map_err(|error| error.to_string())?;
                if mime != b"application/vnd.oasis.opendocument.text"
                    || !seen.contains("content.xml")
                {
                    return Err("archive does not contain an OpenDocument Text document".into());
                }
            }
        }
        _ => return Err("select a DOC, DOCX, or ODT document".into()),
    }
    Ok(())
}

fn libreoffice_path() -> Result<PathBuf, DocumentError> {
    if let Some(path) = env::var_os("DOCUFORGE_LIBREOFFICE") {
        let path = PathBuf::from(path);
        if !path.is_absolute() {
            return Err(DocumentError::Office(
                "DOCUFORGE_LIBREOFFICE must be an absolute executable path".into(),
            ));
        }
        return Ok(path);
    }
    if cfg!(target_os = "windows") {
        return env::var_os("ProgramFiles")
            .map(PathBuf::from)
            .map(|base| base.join("LibreOffice/program/soffice.com"))
            .ok_or_else(|| {
                DocumentError::Office("set DOCUFORGE_LIBREOFFICE to soffice.com".into())
            });
    }
    if cfg!(target_os = "macos") {
        return Ok(PathBuf::from(
            "/Applications/LibreOffice.app/Contents/MacOS/soffice",
        ));
    }
    Ok(PathBuf::from("soffice"))
}

fn run_converter(
    executable: &Path,
    directory: &Path,
    profile: &Url,
    input: &Path,
    timeout: Duration,
) -> Result<(), DocumentError> {
    let fail = |error: io::Error| DocumentError::Office(error.to_string());
    let stdout = File::create(directory.join("stdout.log")).map_err(fail)?;
    let stderr = File::create(directory.join("stderr.log")).map_err(fail)?;
    let mut command = CommandWrap::with_new(executable, |command| {
        command.current_dir(directory).env_clear();
        for key in [
            "PATH",
            "HOME",
            "LANG",
            "LC_ALL",
            "SYSTEMROOT",
            "WINDIR",
            "USERPROFILE",
        ] {
            if let Some(value) = env::var_os(key) {
                command.env(key, value);
            }
        }
        command
            .env("TMPDIR", directory)
            .env("TMP", directory)
            .env("TEMP", directory)
            .arg(format!("-env:UserInstallation={profile}"))
            .args([
                "--headless",
                "--norestore",
                "--convert-to",
                "pdf:writer_pdf_Export",
                "--outdir",
            ])
            .arg(directory)
            .arg(input)
            .stdin(Stdio::null())
            .stdout(stdout)
            .stderr(stderr);
    });
    #[cfg(unix)]
    command.wrap(process_wrap::std::ProcessGroup::leader());
    #[cfg(windows)]
    command.wrap(process_wrap::std::JobObject);
    let mut child = command.spawn().map_err(|error| {
        if error.kind() == io::ErrorKind::NotFound {
            DocumentError::Office("install LibreOffice Writer or set DOCUFORGE_LIBREOFFICE".into())
        } else {
            fail(error)
        }
    })?;
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => return Ok(()),
            Ok(Some(status)) => {
                return Err(DocumentError::Office(format!(
                    "converter exited with {status}"
                )));
            }
            Ok(None) if start.elapsed() < timeout => thread::sleep(Duration::from_millis(50)),
            result => {
                child.kill().map_err(fail)?;
                child.wait().map_err(fail)?;
                return match result {
                    Err(error) => Err(fail(error)),
                    _ => Err(DocumentError::Office("conversion timed out".into())),
                };
            }
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use std::{
        fs,
        os::unix::fs::PermissionsExt,
        time::{Duration, Instant},
    };

    use super::*;

    #[test]
    fn terminates_converter_tree_on_timeout() {
        let directory = tempfile::tempdir().unwrap();
        let script = directory.path().join("converter");
        fs::write(&script, "#!/bin/sh\nsleep 20 &\nwait\n").unwrap();
        fs::set_permissions(&script, fs::Permissions::from_mode(0o700)).unwrap();
        let profile = Url::from_directory_path(directory.path()).unwrap();

        let start = Instant::now();
        let error = run_converter(
            &script,
            directory.path(),
            &profile,
            &script,
            Duration::from_millis(120),
        )
        .unwrap_err();
        assert!(error.to_string().contains("timed out"));
        assert!(start.elapsed() < Duration::from_secs(3));
    }
}
