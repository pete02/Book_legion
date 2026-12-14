mod tests;

use core::error;
use std::collections::{HashMap, HashSet};
use std::error::Error;
use std::fmt;

use xmltree::{Element, XMLNode};

const NAV_ID: &str = "nav";

#[derive(Debug, PartialEq, Eq)]
pub enum SpineIssue {
    Dangling { idref: String },
    Nav { idref: String },
    Duplicate { idref: String },
    NonLinear { idref: String },
}

#[derive(Debug, PartialEq, Eq)]
pub enum SpineError {
    MissingSpine,
    EmptySpine,
}

impl fmt::Display for SpineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SpineError::MissingSpine => write!(f, "epub has no spine, refusing (S1)"),
            SpineError::EmptySpine => write!(f, "spine has no readable itemrefs (S1)"),
        }
    }
}

impl Error for SpineError {}

/// Runs the O4, S1-S4 and N2 spine repairs over an in-memory OPF string.
pub fn fix_spine(mut opf_string: String) -> Result<String, Box<dyn Error>> {
    let issues = validate_spine_issues(&opf_string)?;
    if !issues.is_empty() {
        opf_string = fix_spine_issues(&opf_string, issues)?;
    }

    if count_itemrefs(&opf_string) == 0 {
        return Err(Box::new(SpineError::EmptySpine));
    }

    Ok(opf_string)
}

pub fn validate_spine_issues(
    opf_xml: &str,
) -> Result<Vec<(usize, SpineIssue)>, Box<dyn Error>> {
    let package = Element::parse(opf_xml.as_bytes())?;
    let Some(spine) = spine_of(&package) else {
        return Err(Box::new(SpineError::MissingSpine));
    };

    let manifest_ids = manifest_items(opf_xml)?;
    let mut seen: HashSet<String> = HashSet::new();
    let mut issues = Vec::new();

    for (index, node) in spine.children.iter().enumerate() {
        let Some(itemref) = itemref_at(node) else {
            continue;
        };

        let Some(idref) = itemref.attributes.get("idref") else {
            issues.push((index, SpineIssue::Dangling { idref: String::new() }));
            continue;
        };

        if idref == NAV_ID {
            issues.push((index, SpineIssue::Nav { idref: idref.clone() }));
        } else if !manifest_ids.contains_key(idref) {
            issues.push((index, SpineIssue::Dangling { idref: idref.clone() }));
        } else if !seen.insert(idref.clone()) {
            issues.push((index, SpineIssue::Duplicate { idref: idref.clone() }));
        } else if itemref.attributes.get("linear").map(String::as_str) == Some("no") {
            issues.push((index, SpineIssue::NonLinear { idref: idref.clone() }));
        }
    }

    Ok(issues)
}

pub fn fix_spine_issues(
    opf_xml: &str,
    issues: Vec<(usize, SpineIssue)>,
) -> Result<String, Box<dyn Error>> {
    let mut package = Element::parse(opf_xml.as_bytes())?;

    let spine_index = package
        .children
        .iter()
        .position(is_spine)
        .ok_or(SpineError::MissingSpine)?;

    let spine = match &mut package.children[spine_index] {
        XMLNode::Element(elem) => elem,
        _ => return Err(Box::new(SpineError::MissingSpine)),
    };

    for (index, issue) in issues.into_iter().rev() {
        match issue {
            SpineIssue::Dangling { idref } => {
                spine.children.remove(index);
                eprintln!("DROP: S2: dropping spine itemref with dangling idref '{idref}'");
            }
            SpineIssue::Nav { idref } => {
                spine.children.remove(index);
                eprintln!("DROP: N2: dropping nav itemref '{idref}' from the spine");
            }
            SpineIssue::Duplicate { idref } => {
                spine.children.remove(index);
                eprintln!("DROP: S4: dropping duplicate spine itemref '{idref}'");
            }
            SpineIssue::NonLinear { idref } => {
                let Some(XMLNode::Element(itemref)) = spine.children.get_mut(index) else {
                    continue;
                };
                itemref.attributes.remove("linear");
                eprintln!("FIX: S3: cleared non-linear itemref '{idref}'");
            }
        }
    }

    write_element(&package)
}

pub fn get_idrefs(spine: Element)->(Vec<String>){
    let mut id_refs=Vec::new();
    for (index, node) in spine.children.iter().enumerate() {
        let Some(itemref) = itemref_at(node) else {
            continue;
        };

        let Some(idref) = itemref.attributes.get("idref") else {
            continue;
        };

        id_refs.push(idref.to_owned());
    }

    return (id_refs);
}

pub fn fetch_spine(opf_xml: &str)->Result<Element, Box<dyn error::Error>>{
    let package = Element::parse(opf_xml.as_bytes())?;
    let Some(spine) = spine_of(&package) else {
        return Err(Box::new(SpineError::MissingSpine));
    };

    Ok(spine.to_owned())
}

fn itemref_at(node: &XMLNode) -> Option<&Element> {
    match node {
        XMLNode::Element(elem) if elem.name == "itemref" => Some(elem),
        _ => None,
    }
}

fn is_spine(node: &XMLNode) -> bool {
    matches!(node, XMLNode::Element(elem) if elem.name == "spine")
}

fn spine_of(package: &Element) -> Option<&Element> {
    package.children.iter().find_map(|node| match node {
        XMLNode::Element(elem) if elem.name == "spine" => Some(elem),
        _ => None,
    })
}

fn child_nodes(node: &XMLNode) -> Vec<&XMLNode> {
    match node {
        XMLNode::Element(element) => element.children.iter().collect(),
        _ => Vec::new(),
    }
}

pub fn manifest_items(opf_xml: &str) -> Result<HashMap<String, String>, Box<dyn error::Error>> {
    let root= Element::parse(opf_xml.as_bytes())?;
    let Some(manifest) = root.get_child("manifest") else {
        return Err("could not get maifest".into())
    };

    Ok(manifest
        .children
        .iter()
        .filter_map(|node| match node {
            XMLNode::Element(elem) if elem.name == "item" => {
                let id = elem.attributes.get("id")?;
                let href = elem.attributes.get("href")?;

                Some((id.clone(), href.clone()))
            }
            _ => None,
        })
        .collect())
}

pub fn manifest_items_with_property(
    opf_xml: &str,
    property: &str,
) -> Result<HashMap<String, String>, Box<dyn error::Error>> {
    let root = Element::parse(opf_xml.as_bytes())?;
    let manifest = root
        .get_child("manifest")
        .ok_or("could not find manifest")?;

    Ok(manifest
        .children
        .iter()
        .filter_map(XMLNode::as_element)
        .filter(|item| item.name == "item")
        .filter(|item| {
            item.attributes
                .get("properties")
                .is_some_and(|props| props.split_whitespace().any(|p| p == property))
        })
        .filter_map(|item| {
            let id = item.attributes.get("id")?;
            let href = item.attributes.get("href")?;
            Some((id.clone(), href.clone()))
        })
        .collect())
}


fn count_itemrefs(opf_xml: &str) -> usize {
    let Ok(package) = Element::parse(opf_xml.as_bytes()) else {
        return 0;
    };
    let Some(spine) = spine_of(&package) else {
        return 0;
    };
    spine.children.iter().filter(|node| itemref_at(node).is_some()).count()
}

fn write_element(root: &Element) -> Result<String, Box<dyn Error>> {
    let mut buf = Vec::new();
    root.write(&mut buf)?;
    Ok(String::from_utf8(buf)?)
}
