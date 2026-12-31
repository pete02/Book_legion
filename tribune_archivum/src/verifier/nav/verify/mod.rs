use core::error;
use std::{fs::File, io::Read, path::Path};

use xmltree::{Element, XMLNode};
use zip::ZipArchive;

use crate::verifier::{helpers::get_element_as_string, nav::find_nav::check_well_formed};

#[cfg(test)]
mod tests;
#[derive(PartialEq, Debug)]
pub enum ValidationErrors{
    Valid(String),
    NoList,
    NoItems,
}



pub fn verify(nav: &str, nav_path:&str,  zip: &mut ZipArchive<File>)->Result<ValidationErrors, Box<dyn error::Error>>{
    check_well_formed(nav)?;
    let mut root=Element::parse(nav.as_bytes())?;
    
    let Some(nav)=root.get_mut_child("body")
        .and_then(|f|{
            hoist_toc_nav(f);
            f.get_mut_child("nav")
        })
    else{
        return Ok(ValidationErrors::NoList);
    };

    merge_lists(nav);

    let Some(ol) = nav.get_mut_child("ol") else {
        return Ok(ValidationErrors::NoList);
    };
    clean_element(ol);

    
    for (i,li) in ol.children.iter_mut().filter_map(XMLNode::as_mut_element).enumerate() {
        if let Some(a) = li.get_mut_child("a") {
             clean_href(a);
            trim_label(a, i+1);
        }
    }

    ol.children.retain(|node|{
        node.as_element().is_some_and(|element: &Element|verify_list_element(element, zip, nav_path))
    });


    if ol.children.len() ==0{
        println!("no children");
        return Ok(ValidationErrors::NoItems)
    }

    add_toc_property(&mut root);

    let text=get_element_as_string(&root)?;

    Ok(ValidationErrors::Valid(text))
}

fn verify_list_element(elem: &Element, zip: &mut ZipArchive<File>, path:&str)->bool{
    let parent=Path::new(path).parent();
    if elem.name != "li"{
        println!("not an li");
        return false;
    }

    let Some(a)=elem.get_child("a") else{return false};

    if !a.get_text().is_some_and(|f|f.len()>0){
        println!("no text");
        return false
    }

    let Some(href)=a.attributes.get("href") else{
        println!("no href");
        return false
    };

    let Some(full_href)=resolve_href(path, href) else{
        println!("href escaping zip");
        return false
    };


    let Ok(mut file)=zip.by_name(&full_href) else{
        println!("no such href: {href}");
        return false
    };
    let mut text=String::new();
    let _= file.read_to_string(&mut text);
    check_well_formed(&text).is_ok()
}

fn trim_label(a: &mut Element, i: usize) {
    if let Some(XMLNode::Text(text)) = a.children.first_mut() {
        *text = text.trim_start().to_string();
    }
    if let Some(XMLNode::Text(text)) = a.children.last_mut() {
        *text = text.trim_end().to_string();
    }
    if !has_text(a) {
        a.children.push(XMLNode::Text(format!("Chapter {i}")));
    }
}

fn has_text(element: &Element) -> bool {
    element.children.iter().any(|node| match node {
        XMLNode::Text(text) | XMLNode::CData(text) => !text.trim().is_empty(),
        XMLNode::Element(child) => has_text(child),
        _ => false,
    })
}


fn add_toc_property(root: &mut Element){
if let Some(nav) = root
    .get_mut_child("body")
    .and_then(|body| body.get_mut_child("nav"))
    {
        if let Some(value) = nav.attributes.remove("type") {
            nav.attributes.insert("epub:type".to_string(), value);
        }
    }
}




pub fn clean_element(elem: &mut Element) {
    let children = std::mem::take(&mut elem.children);
    elem.children = return_needed_children(&elem.name, children);
}

pub fn return_needed_children(parent: &str, children: Vec<XMLNode>) -> Vec<XMLNode> {
    let mut kept = match parent {
        "ol" => unwrap_until(children, |element| element.name == "li"),
        "li" => unwrap_until(children, |element| match element.name.as_str() {
            "a" | "ol" => true,
            "span" => !contains_link(element),
            _ => false,
        }),
        _ => return children,
    };

    // A span is only a heading when there is no link.
    if kept.iter().any(|node| is_named(node, "a")) {
        kept.retain(|node| !is_named(node, "span"));
    }

    for element in kept.iter_mut().filter_map(XMLNode::as_mut_element) {
        clean_element(element);
    }
    kept.retain(|node| !is_empty_list(node));
    if parent == "ol" {
        kept = kept.into_iter().flat_map(flatten_item).collect();
    }
    kept
}

/// Unwraps elements until reaching ones that `wanted` accepts.
fn unwrap_until(nodes: Vec<XMLNode>, wanted: fn(&Element) -> bool) -> Vec<XMLNode> {
    let mut found = Vec::new();

    for node in nodes {
        let XMLNode::Element(element) = node else {
            continue;
        };

        if wanted(&element) {
            found.push(XMLNode::Element(element));
        } else {
            found.extend(unwrap_until(element.children, wanted));
        }
    }

    found
}

fn contains_link(element: &Element) -> bool {
    element
        .children
        .iter()
        .filter_map(XMLNode::as_element)
        .any(|child| child.name == "a" || contains_link(child))
}

fn is_named(node: &XMLNode, name: &str) -> bool {
    node.as_element().is_some_and(|element| element.name == name)
}

fn is_empty_list(node: &XMLNode) -> bool {
    node.as_element()
        .is_some_and(|element| element.name == "ol" && element.children.is_empty())
}

fn merge_lists(nav: &mut Element) {
    let mut items = Vec::new();

    for list in nav.children.iter_mut().filter_map(XMLNode::as_mut_element) {
        if list.name == "ol" {
            items.append(&mut list.children);
        }
    }

    let mut is_first = true;

    nav.children.retain_mut(|node| match node.as_mut_element() {
        Some(list) if list.name == "ol" => {
            if !is_first {
                return false;
            }
            is_first = false;
            list.children = std::mem::take(&mut items);
            true
        }
        _ => true,
    });
}
/// Flattens one `li`: the item itself (if it has a link) followed by the
/// items of any nested lists. Nested lists were already flattened when the
/// `li` was cleaned, so one level of lifting is enough.
fn flatten_item(node: XMLNode) -> Vec<XMLNode> {
    let XMLNode::Element(mut li) = node else {
        return vec![node];
    };
    if li.name != "li" {
        return vec![XMLNode::Element(li)];
    }

    let mut nested = Vec::new();
    let mut rest = Vec::new();
    for child in std::mem::take(&mut li.children) {
        match child {
            XMLNode::Element(list) if list.name == "ol" => nested.extend(list.children),
            other => rest.push(other),
        }
    }
    li.children = rest;

    let mut out = Vec::new();
    // An li without a link (e.g. a span heading) is dropped; its children
    // are still promoted.
    if li.get_child("a").is_some() {
        out.push(XMLNode::Element(li));
    }
    out.extend(nested);
    out
}

fn hoist_toc_nav(body: &mut Element) {
    let mut navs = take_toc_navs(body).into_iter();
    let merged = navs.next().map(|mut first| {
        first.children.extend(navs.flat_map(|nav| nav.children));
        XMLNode::Element(first)
    });
    body.children = merged.into_iter().collect();
}

fn take_toc_navs(element: &mut Element) -> Vec<Element> {
    let mut navs = Vec::new();
    for node in std::mem::take(&mut element.children) {
        match node {
            XMLNode::Element(child) if is_toc_nav(&child) => navs.push(child),
            XMLNode::Element(mut child) => {
                navs.extend(take_toc_navs(&mut child));
                element.children.push(XMLNode::Element(child));
            }
            other => element.children.push(other),
        }
    }
    navs
}

fn is_toc_nav(element: &Element) -> bool {
    element.name == "nav" && element.attributes.get("type").is_some_and(|kind| kind == "toc")
}

fn into_children(node: XMLNode) -> Vec<XMLNode> {
    match node {
        XMLNode::Element(element) => element.children,
        _ => Vec::new(),
    }
}


fn clean_href(element: &mut Element){
    if let Some(href)=element.attributes.get_mut("href") &&
        let Some(feagmet_start)=href.find("#"){
        href.truncate(feagmet_start);
    }
}


fn resolve_href(nav_path: &str, href: &str) -> Option<String> {
    let mut parts: Vec<&str> = nav_path.split('/').collect();
    parts.pop();

    for part in href.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            name => parts.push(name),
        }
    }

    Some(parts.join("/"))
}