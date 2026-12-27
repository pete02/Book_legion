use std::{fs::File, io::Read};

use percent_encoding::percent_decode_str;
use zip::ZipArchive;

pub fn entry_name(href: &str) -> String {
    percent_decode_str(href).decode_utf8_lossy().into_owned()
}

pub fn read_entry(zip: &mut ZipArchive<File>, href: &str) -> Option<Vec<u8>> {
    let index = zip
        .index_for_name(href)
        .or_else(|| zip.index_for_name(&entry_name(href)))?;
    let mut bytes = Vec::new();
    zip.by_index(index).ok()?.read_to_end(&mut bytes).ok()?;
    Some(bytes)
}