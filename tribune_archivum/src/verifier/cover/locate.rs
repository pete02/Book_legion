use std::fs::File;

use xmltree::{Element, XMLNode};
use zip::ZipArchive;

use super::{opf, zip_entry::read_entry};

pub fn find_cover_href(package: &Element, zip: &mut ZipArchive<File>) -> Option<String> {
    flagged_cover_image(package)
        .or_else(|| image_named_by_meta(package))
        .or_else(|| image_referenced_by_guide(package, zip))
        .or_else(|| image_of_first_spine_item(package, zip))
}

fn flagged_cover_image(package: &Element) -> Option<String> {
    opf::items(package)
        .find(|item| opf::is_image(item) && opf::has_property(item, opf::COVER_PROPERTY))
        .and_then(image_href)
}

fn image_named_by_meta(package: &Element) -> Option<String> {
    let item = opf::item_with_id(package, opf::cover_meta_target(package)?)?;
    image_href(item)
}

fn image_referenced_by_guide(package: &Element, zip: &mut ZipArchive<File>) -> Option<String> {
    let item = opf::item_with_href(package, opf::guide_cover_href(package)?)?;
    image_or_image_inside(package, zip, item)
}

fn image_of_first_spine_item(package: &Element, zip: &mut ZipArchive<File>) -> Option<String> {
    let item = opf::item_with_id(package, opf::first_spine_idref(package)?)?;
    image_or_image_inside(package, zip, item)
}

fn image_href(item: &Element) -> Option<String> {
    if !opf::is_image(item) {
        return None;
    }
    opf::href_of(item).map(str::to_string)
}

fn image_or_image_inside(
    package: &Element,
    zip: &mut ZipArchive<File>,
    item: &Element,
) -> Option<String> {
    if opf::is_image(item) {
        return image_href(item);
    }
    first_image_in_document(package, zip, opf::href_of(item)?)
}

fn first_image_in_document(
    package: &Element,
    zip: &mut ZipArchive<File>,
    document_href: &str,
) -> Option<String> {
    let document = Element::parse(read_entry(zip, document_href)?.as_slice()).ok()?;
    let source = first_image_source(&document)?;
    let image = opf::item_with_href(package, &resolve_relative(document_href, source))?;
    image_href(image)
}

/// Covers both XHTML `<img src>` and SVG `<image xlink:href>`; xmltree keeps
/// only the local attribute name.
fn first_image_source(element: &Element) -> Option<&str> {
    let own = match element.name.as_str() {
        "img" => element.attributes.get("src"),
        "image" => element.attributes.get("href"),
        _ => None,
    };
    own.map(String::as_str).or_else(|| {
        element
            .children
            .iter()
            .filter_map(XMLNode::as_element)
            .find_map(first_image_source)
    })
}

fn resolve_relative(base_href: &str, relative: &str) -> String {
    let relative = relative.split('#').next().unwrap_or_default();
    let mut parts: Vec<&str> = base_href.split('/').collect();
    parts.pop();
    for segment in relative.split('/') {
        match segment {
            ".." => {
                parts.pop();
            }
            "." | "" => {}
            name => parts.push(name),
        }
    }
    parts.join("/")
}