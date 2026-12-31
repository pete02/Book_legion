use std::{
    error::Error,
    fs::File,
    io::{self, Read},
};

use zip::{ZipArchive, ZipWriter, read::ZipFile};

use crate::verifier::helpers::read_file_to_text;

#[cfg(test)]
mod tests;

const MIMETYPE_NAME: &str = "mimetype";
const MIMETYPE: &str = "application/epub+zip";
const MAX_ENTRIES: usize = 10_000;
const MAX_ENTRY_SIZE: u64 = 100 * 1024 * 1024;
const MAX_TOTAL_SIZE: u64 = 500 * 1024 * 1024;
const MAX_COMPRESSION_RATIO: u64 = 100;

pub fn verify_archive(file: File) -> Result<ZipArchive<File>, Box<dyn Error>> {
    let mut zip = ZipArchive::new(file)?;
    verify_entry_count(&zip)?;
    let names = verify_entries(&mut zip)?;
    verify_mimetype(&mut zip)?;
    normalize_names(zip, &names)
}

fn verify_entry_count(zip: &ZipArchive<File>) -> Result<(), Box<dyn Error>> {
    if zip.len() > MAX_ENTRIES {
        return Err("Too many entries".into());
    }
    Ok(())
}

fn verify_entries(zip: &mut ZipArchive<File>) -> Result<Vec<String>, Box<dyn Error>> {
    let mut names = Vec::with_capacity(zip.len());
    let mut total_size = 0;
    for index in 0..zip.len() {
        names.push(verify_metadata(&zip.by_index_raw(index)?)?);
        total_size += verify_size(zip.by_index(index)?)?;
        if total_size > MAX_TOTAL_SIZE {
            return Err("Archive is too large".into());
        }
    }
    Ok(names)
}

fn verify_metadata(entry: &ZipFile<File>) -> Result<String, Box<dyn Error>> {
    if entry.is_symlink() {
        return Err("Symlinks are not allowed".into());
    }
    if entry.encrypted() {
        return Err("Encrypted entries are not allowed".into());
    }
    verify_name(entry.name_raw())
}

fn verify_name(raw: &[u8]) -> Result<String, Box<dyn Error>> {
    let name = std::str::from_utf8(raw)?;
    if name.chars().any(char::is_control) {
        return Err("Entry name contains control characters".into());
    }
    let normalized = name.replace('\\', "/");
    if is_absolute(&normalized) || escapes_root(&normalized) {
        return Err("Entry name escapes the archive".into());
    }
    Ok(normalized)
}

fn is_absolute(name: &str) -> bool {
    let has_drive_letter = matches!(name.as_bytes(), [drive, b':', ..] if drive.is_ascii_alphabetic());
    name.starts_with('/') || has_drive_letter
}

fn escapes_root(name: &str) -> bool {
    name.split('/')
        .try_fold(0usize, |depth, part| match part {
            ".." => depth.checked_sub(1),
            "" | "." => Some(depth),
            _ => Some(depth + 1),
        })
        .is_none()
}

fn verify_size(entry: ZipFile<File>) -> Result<u64, Box<dyn Error>> {
    let compressed_size = entry.compressed_size();
    let limit = MAX_ENTRY_SIZE.min(compressed_size.saturating_mul(MAX_COMPRESSION_RATIO));
    let size = io::copy(&mut entry.take(limit + 1), &mut io::sink())?;
    if size > limit {
        return Err("Entry is too large or too compressed".into());
    }
    Ok(size)
}

fn verify_mimetype(zip: &mut ZipArchive<File>) -> Result<(), Box<dyn Error>> {
    //verify_mimetype_placement(zip)?;
    if read_file_to_text(zip, MIMETYPE_NAME)? != MIMETYPE {
        return Err("Incorrect type".into());
    }
    Ok(())
}

fn verify_mimetype_placement(zip: &mut ZipArchive<File>) -> Result<(), Box<dyn Error>> {
    let entry = zip.by_name(MIMETYPE_NAME)?;
    if entry.header_start() != 0 {
        return Err("mimetype is not the first entry".into());
    }

    Ok(())
}

fn normalize_names(
    mut zip: ZipArchive<File>,
    names: &[String],
) -> Result<ZipArchive<File>, Box<dyn Error>> {
    if has_names(&mut zip, names)? {
        return Ok(zip);
    }
    let mut writer = ZipWriter::new(tempfile::tempfile()?);
    for (index, name) in names.iter().enumerate() {
        writer.raw_copy_file_rename(zip.by_index_raw(index)?, name.as_str())?;
    }
    Ok(ZipArchive::new(writer.finish()?)?)
}

fn has_names(zip: &mut ZipArchive<File>, names: &[String]) -> Result<bool, Box<dyn Error>> {
    for (index, name) in names.iter().enumerate() {
        if zip.by_index_raw(index)?.name() != name.as_str() {
            return Ok(false);
        }
    }
    Ok(true)
}

use zip::write::SimpleFileOptions;

pub fn copy_archive(
    read_archive: &mut ZipArchive<File>,
    write_archive: &mut ZipWriter<File>,
    excluded: &[String],
) -> Result<(), Box<dyn Error>> {
    for i in 0..read_archive.len() {
        let mut file = read_archive.by_index(i)?;
        let name = file.name().to_string();

        if excluded.contains(&name) {
            continue;
        }

        let options = SimpleFileOptions::default()
            .compression_method(file.compression());

        write_archive.start_file(name, options)?;

        std::io::copy(&mut file, write_archive)?;
    }

    Ok(())
}



use sha2::{Sha256, Digest};
use std::io::{ Seek, SeekFrom};

pub fn calculate_file_hash(mut file: &File) -> Result<String, Box<dyn Error>> {
    file.seek(SeekFrom::Start(0))?;

    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 8192];

    loop {
        let bytes_read = file.read(&mut buffer)?;

        if bytes_read == 0 {
            break;
        }

        hasher.update(&buffer[..bytes_read]);
    }

    Ok(hex::encode(hasher.finalize()))
}