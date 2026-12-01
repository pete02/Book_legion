mod tests;

use std::collections::HashSet;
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
    let root = Element::parse(opf_string.as_bytes())?;
    let spine_count = root.children.iter().filter(|node| is_spine(node)).count();

    if spine_count > 1 {
        opf_string = merge_spines(&opf_string)?;
    }

    let issues = validate_spine_issues(&opf_string)?;
    if !issues.is_empty() {
        opf_string = fix_spine_issues(&opf_string, issues)?;
    }

    if count_itemrefs(&opf_string) == 0 {
        return Err(Box::new(SpineError::EmptySpine));
    }

    Ok(opf_string)
}

/// Folds every extra `<spine>` into the first one, keeping document order and
/// dropping itemrefs that are already present (O4).
pub fn merge_spines(opf_xml: &str) -> Result<String, Box<dyn Error>> {
    let mut package = Element::parse(opf_xml.as_bytes())?;

    let spine_positions: Vec<usize> = package
        .children
        .iter()
        .enumerate()
        .filter(|(_, node)| is_spine(node))
        .map(|(index, _)| index)
        .collect();

    let Some(&first_index) = spine_positions.first() else {
        return Err(Box::new(SpineError::MissingSpine));
    };

    let mut carried: Vec<XMLNode> = Vec::new();
    let mut moved_count = 0usize;

    for &later_index in spine_positions.iter().skip(1) {
        let XMLNode::Element(later_spine) = &package.children[later_index] else {
            continue;
        };

        let kept = child_nodes(&package.children[first_index]);
        for child in &later_spine.children {
            if kept.contains(&child) || carried.contains(child) {
                continue;
            }
            carried.push(child.clone());
            moved_count += 1;
        }
    }

    for &later_index in spine_positions.iter().skip(1).rev() {
        package.children.remove(later_index);
    }

    let XMLNode::Element(first_spine) = &mut package.children[first_index] else {
        return Err(Box::new(SpineError::MissingSpine));
    };
    first_spine.children.extend(carried);

    if moved_count > 0 {
        eprintln!("MERGE: O4: moved {moved_count} itemref(s) into the first spine");
    }

    write_element(&package)
}

pub fn validate_spine_issues(
    opf_xml: &str,
) -> Result<Vec<(usize, SpineIssue)>, Box<dyn Error>> {
    let package = Element::parse(opf_xml.as_bytes())?;
    let Some(spine) = spine_of(&package) else {
        return Err(Box::new(SpineError::MissingSpine));
    };

    let manifest_ids = manifest_item_ids(&package);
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
        } else if !manifest_ids.contains(idref) {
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

fn manifest_item_ids(root: &Element) -> HashSet<String> {
    let Some(manifest) = root.get_child("manifest") else {
        return HashSet::new();
    };

    manifest
        .children
        .iter()
        .filter_map(|node| match node {
            XMLNode::Element(elem) if elem.name == "item" => {
                elem.attributes.get("id").cloned()
            }
            _ => None,
        })
        .collect()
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
