use xmltree::{Element, XMLNode};

pub const COVER_ID: &str = "cover";
pub const COVER_PROPERTY: &str = "cover-image";

fn child_elements(element: &Element) -> impl Iterator<Item = &Element> {
    element.children.iter().filter_map(XMLNode::as_element)
}

fn attribute<'a>(element: &'a Element, name: &str) -> Option<&'a str> {
    element.attributes.get(name).map(String::as_str)
}

pub fn items(package: &Element) -> impl Iterator<Item = &Element> {
    package
        .get_child("manifest")
        .into_iter()
        .flat_map(child_elements)
        .filter(|element| element.name == "item")
}

fn items_mut(package: &mut Element) -> impl Iterator<Item = &mut Element> {
    package
        .get_mut_child("manifest")
        .into_iter()
        .flat_map(|manifest| manifest.children.iter_mut())
        .filter_map(XMLNode::as_mut_element)
        .filter(|element| element.name == "item")
}

pub fn href_of(item: &Element) -> Option<&str> {
    attribute(item, "href")
}

fn id_of(item: &Element) -> Option<&str> {
    attribute(item, "id")
}

pub fn is_image(item: &Element) -> bool {
    attribute(item, "media-type").is_some_and(|media_type| media_type.starts_with("image/"))
}

pub fn has_property(item: &Element, property: &str) -> bool {
    attribute(item, "properties")
        .is_some_and(|properties| properties.split_whitespace().any(|p| p == property))
}

pub fn item_with_id<'a>(package: &'a Element, id: &str) -> Option<&'a Element> {
    items(package).find(|item| id_of(item) == Some(id))
}

pub fn item_with_href<'a>(package: &'a Element, href: &str) -> Option<&'a Element> {
    items(package).find(|item| href_of(item) == Some(href))
}

fn is_cover_meta(element: &Element) -> bool {
    element.name == "meta" && attribute(element, "name") == Some("cover")
}

pub fn cover_meta_target(package: &Element) -> Option<&str> {
    package
        .get_child("metadata")
        .into_iter()
        .flat_map(child_elements)
        .find(|element| is_cover_meta(element))
        .and_then(|meta| attribute(meta, "content"))
}

pub fn guide_cover_href(package: &Element) -> Option<&str> {
    let reference = package
        .get_child("guide")
        .into_iter()
        .flat_map(child_elements)
        .find(|element| element.name == "reference" && attribute(element, "type") == Some("cover"))?;
    attribute(reference, "href")?.split('#').next()
}

pub fn first_spine_idref(package: &Element) -> Option<&str> {
    let itemref = package
        .get_child("spine")
        .into_iter()
        .flat_map(child_elements)
        .find(|element| element.name == "itemref")?;
    attribute(itemref, "idref")
}

pub fn book_title(package: &Element) -> String {
    package
        .get_child("metadata")
        .and_then(|metadata| metadata.get_child("title"))
        .and_then(|title| title.get_text())
        .map(|text| text.trim().to_string())
        .filter(|text| !text.is_empty())
        .unwrap_or_else(|| "Untitled".to_string())
}

/// Makes the item at `href` the one and only cover: it gets `id="cover"` and
/// `properties="cover-image"`, every other claim to either is released, and
/// the legacy `<meta name="cover">` is dropped.
pub fn install_cover(package: &mut Element, href: &str, media_type: &str) {
    free_cover_id_for(package, href);
    strip_cover_property_from_other_items(package, href);
    ensure_cover_item(package, href, media_type);
    remove_cover_meta(package);
}

fn free_cover_id_for(package: &mut Element, href: &str) {
    let held_by_other_item =item_with_id(package, COVER_ID).is_some_and(|item| href_of(item) != Some(href));
    if held_by_other_item {
        let new_id = unused_id(package, "cover-original");
        rename_id(package, COVER_ID, &new_id);
    }
}

fn unused_id(package: &Element, base: &str) -> String {
    (1..)
        .map(|number| format!("{base}-{number}"))
        .find(|candidate| item_with_id(package, candidate).is_none())
        .expect("an unused id always exists")
}

fn rename_id(package: &mut Element, old: &str, new: &str) {
    if let Some(item) = items_mut(package).find(|item| id_of(item) == Some(old)) {
        item.attributes.insert("id".to_string(), new.to_string());
    }
    redirect_itemrefs(package, old, new);
}

fn redirect_itemrefs(package: &mut Element, old: &str, new: &str) {
    let Some(spine) = package.get_mut_child("spine") else {
        return;
    };
    for itemref in spine.children.iter_mut().filter_map(XMLNode::as_mut_element) {
        if attribute(itemref, "idref") == Some(old) {
            itemref.attributes.insert("idref".to_string(), new.to_string());
        }
    }
}

fn strip_cover_property_from_other_items(package: &mut Element, href: &str) {
    for item in items_mut(package).filter(|item| href_of(item) != Some(href)) {
        remove_property(item, COVER_PROPERTY);
    }
}

fn ensure_cover_item(package: &mut Element, href: &str, media_type: &str) {
    let previous_id = item_with_href(package, href)
        .and_then(id_of)
        .filter(|id| *id != COVER_ID)
        .map(str::to_string);
    if let Some(previous_id) = previous_id {
        rename_id(package, &previous_id, COVER_ID);
    }

    if let Some(item) = items_mut(package).find(|item| href_of(item) == Some(href)) {
        describe_as_cover(item, media_type);
        return;
    }
    push_cover_item(package, href, media_type);
}

fn push_cover_item(package: &mut Element, href: &str, media_type: &str) {
    let Some(manifest) = package.get_mut_child("manifest") else {
        return;
    };
    let mut item = Element::new("item");
    item.namespace = manifest.namespace.clone();
    item.attributes.insert("href".to_string(), href.to_string());
    describe_as_cover(&mut item, media_type);
    manifest.children.push(XMLNode::Element(item));
}

fn describe_as_cover(item: &mut Element, media_type: &str) {
    item.attributes.insert("id".to_string(), COVER_ID.to_string());
    item.attributes.insert("media-type".to_string(), media_type.to_string());
    add_property(item, COVER_PROPERTY);
}

fn add_property(item: &mut Element, property: &str) {
    if has_property(item, property) {
        return;
    }
    let properties = item.attributes.entry("properties".to_string()).or_default();
    if !properties.is_empty() {
        properties.push(' ');
    }
    properties.push_str(property);
}

fn remove_property(item: &mut Element, property: &str) {
    let Some(current) = item.attributes.get("properties") else {
        return;
    };
    let remaining = current
        .split_whitespace()
        .filter(|existing| *existing != property)
        .collect::<Vec<_>>()
        .join(" ");
    if remaining.is_empty() {
        item.attributes.remove("properties");
    } else {
        item.attributes.insert("properties".to_string(), remaining);
    }
}

fn remove_cover_meta(package: &mut Element) {
    let Some(metadata) = package.get_mut_child("metadata") else {
        return;
    };
    metadata
        .children
        .retain(|node| !node.as_element().is_some_and(is_cover_meta));
}