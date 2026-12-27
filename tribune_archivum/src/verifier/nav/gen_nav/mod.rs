use std::{fs::File, io::Read};

use xmltree::{Element, XMLNode};
use zip::ZipArchive;

use crate::verifier::{manifest, nav::toc_to_nav::render_nav_document, spine::{self, get_idrefs, manifest_items}};

#[cfg(test)]
mod tests;

pub fn generate_nav(opf: &str, zip: &mut ZipArchive<File>)->Result<String, Box< dyn std::error::Error>>{
    let spine=spine::fetch_spine(opf)?;
    let manifest_items=manifest_items(&opf)?;
    let spine_refs=get_idrefs(spine);
    let mut entries=String::new();

    for (i,id_ref) in spine_refs.iter().enumerate(){
        let Some(href)=manifest_items.get(id_ref)else{
            continue;
        };
        let mut file=zip.by_path(href)?;
        let buf= &mut vec![];
        file.read_to_end(buf)?;
        let title=get_title(buf).unwrap_or((i+1).to_string());


        entries +=&generate_entry(&title, href);

    }
        let nav=render_nav_document(&entries);
    return Ok(nav)
}


fn generate_entry(name:&str, href:&str)->String{
    format!("<li><a href=\"{href}\">{name}</a></li>")
}

fn get_title(data: &[u8]) -> Option<String> {
    let root = Element::parse(data).ok()?;
    let body = root.get_child("body")?;

    body.children.iter().find_map(|node| match node {
        XMLNode::Element(elem) if (1..=6).any(|n| elem.name == format!("h{n}")) => {
            let text=collect_text(elem).trim().to_string();
            if text.len() > 0{
                Some(text)
            }else{
                None
            }
        }
        _ => None,
    })
}
fn collect_text(elem: &Element) -> String {
    elem.children.iter().map(|node| match node {
        XMLNode::Text(text) => text.clone(),
        XMLNode::Element(child) => collect_text(child),
        _ => String::new(),
    }).collect()
}