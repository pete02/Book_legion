use std::{path::{Component, Path, PathBuf}, vec};
use core::error;
use std::{collections::HashSet, error::Error, fs::File, io::Read};

use xmltree::{Element, XMLNode};

use short_id::short_id;
use zip::{HasZipMetadata, ZipArchive};
use url::Url;

use crate::manifest::href;
mod tests;
#[derive(Debug)]
pub enum MediaError{
    NoExtensionFound,
    NotAllowed,
    Missing {ext: String},
    FalseExt {old_ext: String,new_ext: String}
}


pub fn fix_element_types(
    opf_xml: &str,
    issues: Vec<(usize, MediaError)>,
) -> Result<String, Box<dyn std::error::Error>> {
    let mut root = Element::parse(opf_xml.as_bytes())?;
    let manifest = root.get_mut_child("manifest").ok_or("no manifest")?;

    for (index, issue) in issues.into_iter().rev() {
        let Some(XMLNode::Element(elem)) = manifest.children.get_mut(index) else {
            return Err(format!("no element at manifest index {index}").into());
        };

        match issue {
            MediaError::NoExtensionFound => {
                eprintln!("DROP: cannot determine media type: {elem:?}");
                manifest.children.remove(index);
            }
            MediaError::NotAllowed => {
                let media_type = elem.attributes.get("media-type")
                    .map(String::as_str)
                    .unwrap_or("<missing>");

                eprintln!("DROP: unsupported media type: {media_type}");
                manifest.children.remove(index);
            }
            MediaError::FalseExt { old_ext, new_ext } => {
                eprintln!("FIX: media type {old_ext} -> {new_ext}");
                elem.attributes.insert("media-type".into(), new_ext);
            }
            MediaError::Missing { ext }=>{
                eprintln!("FIX: Adding media type {ext}");
                elem.attributes.insert("media-type".into(), ext);
            }
        }
    }

    let mut output = Vec::new();
    root.write(&mut output)?;

    Ok(String::from_utf8(output)?)
}


pub fn validate_allowed_media_type(
    opf_xml: &str,
    opf_path: &str,
    zip: &mut ZipArchive<File>,
) -> Result<Vec<(usize, MediaError)>, Box<dyn Error>> {
    let root = Element::parse(opf_xml.as_bytes())?;
    let manifest = root.get_child("manifest").ok_or("no manifest")?;

    let mut issues = Vec::new();

    for (index, node) in manifest.children.iter().enumerate() {
        let XMLNode::Element(elem) = node else {
            continue;
        };

        if elem.name != "item" {
            continue;
        }

        let Some(href) = get_full_href(elem, opf_path) else {
            continue;
        };

        let mut content = Vec::new();
        zip.by_name(&href)
            .map_err(|_| format!("File is missing: {href}"))?
            .read_to_end(&mut content)?;

        let detected = detect_media_type(&href, &content);


        let Some(media_type) = detected else {
            issues.push((index, MediaError::NoExtensionFound));
            continue;
        };

        if !is_allowed_media_type(media_type) {
            issues.push((index, MediaError::NotAllowed));
            continue;
        }

        let declared = elem.attributes.get("media-type");
        
        if let (Some(sniffed), Some(inferred)) = (detected, declared) {
            if sniffed != inferred {
                issues.push((
                    index,
                    MediaError::FalseExt {
                        old_ext: inferred.to_string(),
                        new_ext: sniffed.to_string(),
                    },
                ));
            }
        }else{
            if declared.is_none(){
                issues.push((index, MediaError::Missing { ext: media_type.to_string() }));
            }
        }
    }

    Ok(issues)
}

use crate::helpers;

fn get_full_href(elem: &Element, opf_path: &str) -> Option<String> {
    helpers::href_to_path(opf_path, elem.attributes.get("href")?)
}

fn detect_media_type(path: &str, content: &[u8]) -> Option<&'static str> {
    sniff_media_type(content).or_else(|| text_media_type_from_extension(path, content))
}

fn text_media_type_from_extension(path: &str, content: &[u8]) -> Option<&'static str> {
    let text = std::str::from_utf8(content).ok()?;

    if text.is_empty() || text.contains('\0') {
        return None;
    }

    media_type_from_extension(path).filter(|media_type| {
        matches!(*media_type, "application/xhtml+xml" | "text/css" | "image/svg+xml")
    })
}

fn text_media_type(path: &str, data: &[u8]) -> Option<&'static str> {
    let text = std::str::from_utf8(data).ok()?;

    if text.is_empty() || text.contains('\0') {
        return None;
    }

    match path.rsplit_once('.')?.1.to_ascii_lowercase().as_str() {
        "xhtml" => Some("application/xhtml+xml"),
        "css" => Some("text/css"),
        "svg" => Some("image/svg+xml"),
        _ => None,
    }
}

fn resolve_media_type(
    href: &str,
    media_type: Option<&str>,
    content: &[u8],
) -> Option<String> {
    if let Some(media_type) = sniff_media_type(content) {
        return Some(media_type.to_string());
    }

    if let Some(media_type) = media_type {
        let media_type = match media_type {
            "application/vnd.ms-opentype" => "font/otf",
            "application/x-font-ttf" => "font/ttf",
            other => other,
        };

        return is_allowed_media_type(media_type)
            .then(|| media_type.to_string());
    }

    media_type_from_extension(href).map(str::to_string)
}

fn sniff_media_type(content: &[u8]) -> Option<&'static str> {

    if content.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if content.starts_with(b"\xff\xd8\xff") {
        Some("image/jpeg")
    } else if content.starts_with(b"GIF87a") || content.starts_with(b"GIF89a") {
        Some("image/gif")
    } else if content.starts_with(b"RIFF")
        && content.get(8..12) == Some(b"WEBP")
    {
        Some("image/webp")
    } else if content.starts_with(b"wOFF") {
        Some("font/woff")
    } else if content.starts_with(b"wOF2") {
        Some("font/woff2")
    } else if content.starts_with(b"OTTO") {
        Some("font/otf")
    } else if content.starts_with(b"\x00\x01\x00\x00") {
        Some("font/ttf")
    } else  if Element::parse(content).is_ok_and(|root| root.name == "svg") {
        Some("image/svg+xml")
    } else {
        None
    }
}

fn media_type_from_extension(href: &str) -> Option<&'static str> {
    match href.rsplit_once('.')?.1.to_ascii_lowercase().as_str() {
        "xhtml" | "html" => Some("application/xhtml+xml"),
        "css" => Some("text/css"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "png" => Some("image/png"),
        "gif" => Some("image/gif"),
        "webp" => Some("image/webp"),
        "svg" => Some("image/svg+xml"),
        "woff" => Some("font/woff"),
        "woff2" => Some("font/woff2"),
        "ttf" => Some("font/ttf"),
        "otf" => Some("font/otf"),
        _ => None,
    }
}

fn is_allowed_media_type(media_type: &str) -> bool {
    matches!(
        media_type,
        "application/xhtml+xml"
            | "text/css"
            | "image/jpeg"
            | "image/png"
            | "image/gif"
            | "image/webp"
            | "image/svg+xml"
            | "font/woff"
            | "font/woff2"
            | "font/ttf"
            | "font/otf"
    )
}
