use xmltree::Element;
use zip::ZipArchive;

use core::error;
use std::error::Error;
use std::fs::File;

pub mod href;
mod media_type;

#[cfg(test)]
mod tests;



pub fn fix_manifest(
    manifest_string: String,
    opf_path: &str,
    mut zip: &mut ZipArchive<File>,
) -> Result<String, Box<dyn Error>> {
    let opf_dir = parent_dir(opf_path);

    let href_errors = href::validate_element_hrefs(&manifest_string, opf_dir, &mut zip)?;
    let xml = href::fix_element_hrefs(&manifest_string, href_errors)?;

    let type_errors = media_type::validate_allowed_media_type(&xml, opf_dir, &mut zip)?;
    let xml = media_type::fix_element_types(&xml, type_errors)?;

    rebase_hrefs(&xml, opf_dir)
}

/// The directory part of a path, including the trailing slash.
fn parent_dir(path: &str) -> &str {
    path.rfind('/').map_or("", |slash| &path[..=slash])
}

use crate::verifier::helpers;

/// Rewrites hrefs relative to `opf_dir` as relative to the ZIP root.
fn rebase_hrefs(xml: &str, opf_dir: &str) -> Result<String, Box<dyn Error>> {
    let mut root = Element::parse(xml.as_bytes())?;
    let manifest = root.get_mut_child("manifest").ok_or("no manifest")?;

    for node in &mut manifest.children {
        let Some(item) = node.as_mut_element() else {
            continue;
        };
        let Some(href) = item.attributes.get_mut("href") else {
            continue;
        };

        let path = helpers::href_to_path(opf_dir, href)
            .ok_or_else(|| format!("cannot rebase href: {href}"))?;
        *href = percent_encoding::utf8_percent_encode(&path, href::HREF_ENCODE_SET).to_string();
    }

    let mut output = Vec::new();
    root.write(&mut output)?;

    Ok(String::from_utf8(output)?)
}
pub fn fetch_manifest(opf_xml: &str)->Result<Element, Box<dyn error::Error>>{
    let root = Element::parse(opf_xml.as_bytes())?;
    let manifest = root.get_child("manifest").ok_or("no manifest")?;
    Ok(manifest.to_owned())
}
