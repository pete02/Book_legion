
use core::error;
use std::collections::HashSet;

use xmltree::{Element, XMLNode};




pub fn fix_unique_ids(manifest_string: &str) -> Result<String, Box<dyn error::Error>>{
    let mut root= Element::parse(manifest_string.as_bytes())?;
    let manifest= root.get_mut_child("manifest").ok_or("no manifest")?;

    manifest.children.retain_mut(|node|{
        let XMLNode::Element(elem)= node else {return true};
        e


        true
    });



    return Ok(manifest_string.to_owned());
}

fn generate_id(
    reserved_ids: &HashSet<String>,
    used_ids: &mut HashSet<String>,
    next_id: &mut usize,
) -> String {
    loop {
        let candidate = format!("generated-item-{}", *next_id);
        *next_id += 1;

        if !reserved_ids.contains(&candidate) && used_ids.insert(candidate.clone()) {
            return candidate;
        }
    }
}

fn item_element(node: &XMLNode) -> Option<&Element> {
    match node {
        XMLNode::Element(element) if element.name == "item" => Some(element),
        _ => None,
    }
}
