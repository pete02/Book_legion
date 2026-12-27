use std::{error, fs::File, io::Read};

use url::Url;
use xmltree::Element;
use zip::ZipArchive;

pub fn get_element_as_string(root: &Element)->Result<String, Box<dyn error::Error>>{
    let mut output = Vec::new();
    root.write(&mut output)?;
    Ok(String::from_utf8(output)?)
}


pub fn read_file_to_text(zip: &mut ZipArchive<File>, href: &str)->Result<String, Box<dyn error::Error>>{
    let mut file=zip.by_name(href)?;
    let mut text= String::new();
    file.read_to_string(&mut text)?;

    Ok(text)
}
#[cfg(test)]
pub mod test_helpers{
    use zip::{ZipWriter, write::SimpleFileOptions};
    use std::io::{Write,Seek, SeekFrom};
    use super::*;


    pub fn make_zip(entries: &[(&str, &[u8])]) -> ZipArchive<File> {
        let mut file = write_zip(entries);
        file.seek(SeekFrom::Start(0)).unwrap();

        ZipArchive::new(file).unwrap()
    }
    pub fn write_zip(entries: &[(&str, &[u8])])->File{
        let file = tempfile::tempfile().unwrap();
        let mut writer = ZipWriter::new(file);

        for (name, content) in entries {
            writer
                .start_file(*name, SimpleFileOptions::default())
                .unwrap();
            writer.write_all(content).unwrap();
        }

        writer.finish().unwrap()
    }
    pub fn create_xml(xml: &str)->String{
        format!(r#"<?xml version="1.0"  encoding="UTF-8"?>{}"#, xml)
    }
}




pub fn href_to_path(opf_path: &str, href: &str) -> Option<String> {
    let href = href.split('#').next()?;

    if href.is_empty() || href.starts_with("//") || Url::parse(href).is_ok() {
        return None;
    }

    let href = percent_encoding::percent_decode_str(href).decode_utf8().ok()?;

    build_absolute_opf_path(opf_path, &href)
}

pub fn build_absolute_opf_path(opf_path: &str, href: &str) -> Option<String> {
    if href.starts_with('/') {
        return None;
    }

    let mut parts = zip_path_components(opf_path)?;
    push_zip_path(&mut parts, href)?;
    Some(parts.join("/"))
}


pub fn relative_zip_path(base_dir: &str, entry: &str) -> Option<String> {
    let base = zip_path_components(base_dir)?;
    let target = zip_path_components(entry)?;

    let common = base
        .iter()
        .zip(&target)
        .take_while(|(a, b)| a == b)
        .count();

    let mut relative = vec![".."; base.len() - common];
    relative.extend_from_slice(&target[common..]);
    Some(relative.join("/"))
}


pub fn push_zip_path<'a>(parts: &mut Vec<&'a str>, path: &'a str) -> Option<()> {
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            name => parts.push(name),
        }
    }
    Some(())
}

pub fn zip_path_components(path: &str) -> Option<Vec<&str>> {
    let mut parts = Vec::new();
    push_zip_path(&mut parts, path)?;
    Some(parts)
}

