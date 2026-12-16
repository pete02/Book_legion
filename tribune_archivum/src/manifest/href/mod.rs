mod tests;
use std::path::{Component, Path, PathBuf};
use core::error;
use std::{collections::HashSet, error::Error, fs::File, io::Read};

use xmltree::{Element, XMLNode};
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC};
pub(crate) const HREF_ENCODE_SET: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'/')
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'~');

use short_id::short_id;
use zip::ZipArchive;

use url::Url;

use crate::manifest::{self, href::HrefIssue::{Duplicate, Missing, NotNormalized, Unresolvable}, fetch_manifest};



/// M2+M5+M3: percent-decodes `href`, strips its fragment, and matches it
/// to a ZIP entry, fixing the case if needed.
///
/// Returns `(entry_name, normalized_href)`, or `None` if the href
/// has a scheme, escapes the ZIP root or matches no entry.

#[derive(Debug, PartialEq)]
pub enum HrefIssue {
    /// DROP: the item has no href.
    Missing,
    /// DROP: the href can't be normalized (includes remote resources).
    Unresolvable { href: String },
    /// DROP: an earlier item has the same normalized href.
    Duplicate { href: String },
    /// FIX: the href must be replaced with `new_href`.
    NotNormalized { href: String, new_href: String },
}

fn normalize_href(
    opf_path: &str,
    href: &str,
    zip: &mut ZipArchive<File>,
) -> Option<(String,String)> {
    let href = href.split('#').next()?;

    if href.is_empty() || href.starts_with("//") || Url::parse(href).is_ok() {
        return None;
    }

    let href = percent_encoding::percent_decode_str(href).decode_utf8().ok()?.to_string();

    let path = build_absolute_opf_path(opf_path, &href)?;
    let index = zip.index_for_name(&path).or_else(|| {
        (0..zip.len()).find(|&i| {
            zip.name_for_index(i)
                .is_some_and(|name| name.eq_ignore_ascii_case(&path))
        })
    })?;

    let entry = zip.name_for_index(index)?;
    let relative_path=relative_zip_path(opf_path, entry)?;
    let new_href =
    percent_encoding::utf8_percent_encode(&relative_path, HREF_ENCODE_SET).to_string();

    Some((entry.to_string(), new_href))

}




pub fn fix_element_hrefs(
    opf_xml: &str,
    issues: Vec<(usize, HrefIssue)>,
) -> Result<String, Box<dyn std::error::Error>> {
    let mut root = Element::parse(opf_xml.as_bytes())?;
    let manifest = root.get_mut_child("manifest").ok_or("no manifest")?;

    // Go backwards so that removals don't shift the indices still to be handled.
    for (index, issue) in issues.into_iter().rev() {
        let Some(XMLNode::Element(elem)) = manifest.children.get_mut(index) else {
            return Err(format!("no element at manifest index {index}").into());
        };

        match issue {
            HrefIssue::Missing => {
                eprintln!("DROP: item has no href: {elem:?}");
                manifest.children.remove(index);
            }
            HrefIssue::Unresolvable { href } => {
                eprintln!("DROP: unresolvable href: {href}");
                manifest.children.remove(index);
            }
            HrefIssue::Duplicate { href } => {
                eprintln!("DROP: duplicate href: {href}");
                manifest.children.remove(index);
            }
            HrefIssue::NotNormalized { href, new_href } => {
                eprintln!("FIX: href {href} -> {new_href}");
                elem.attributes.insert("href".into(), new_href);
            }
        }
    }

    let mut output = Vec::new();
    root.write(&mut output)?;

    Ok(String::from_utf8(output)?)
}


pub fn validate_element_hrefs(
    opf_xml: &str,
    opf_path: &str,
    zip: &mut ZipArchive<File>,
) -> Result<Vec<(usize, HrefIssue)>, Box<dyn std::error::Error>> {
    let manifest=fetch_manifest(opf_xml)?;

    let mut hrefs = HashSet::new();
    let mut issues = Vec::new();

    for (index, node) in manifest.children.iter().enumerate() {
        let XMLNode::Element(elem) = node else { continue };
        if elem.name != "item" {continue;}

        let Some(href) = elem.attributes.get("href").cloned() else {
            issues.push((index, HrefIssue::Missing));
            continue;
        };

        let Some((_, new_href)) = normalize_href(opf_path, &href, zip) else {
            issues.push((index, HrefIssue::Unresolvable { href }));
            continue;
        };

        if !hrefs.insert(new_href.clone()) {
            issues.push((index, HrefIssue::Duplicate { href: new_href }));
            continue;
        }

        if href != new_href {
            issues.push((index, HrefIssue::NotNormalized { href, new_href }));
        }
    }

    Ok(issues)
}

pub fn build_absolute_opf_path(opf_path: &str, href: &str) -> Option<String> {
    if href.starts_with('/') {
        return None;
    }

    let mut parts = zip_path_components(opf_path)?;
    push_zip_path(&mut parts, href)?;
    Some(parts.join("/"))
}

fn relative_zip_path(base_dir: &str, entry: &str) -> Option<String> {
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


fn push_zip_path<'a>(parts: &mut Vec<&'a str>, path: &'a str) -> Option<()> {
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

fn zip_path_components(path: &str) -> Option<Vec<&str>> {
    let mut parts = Vec::new();
    push_zip_path(&mut parts, path)?;
    Some(parts)
}


pub(crate) fn href_to_path(opf_path: &str, href: &str) -> Option<String> {
    let href = href.split('#').next()?;

    if href.is_empty() || href.starts_with("//") || Url::parse(href).is_ok() {
        return None;
    }

    let href = percent_encoding::percent_decode_str(href).decode_utf8().ok()?;

    build_absolute_opf_path(opf_path, &href)
}