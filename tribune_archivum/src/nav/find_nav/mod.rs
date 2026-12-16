use std::{collections::HashMap, default, error, fs::File, io::Read, ops::IndexMut};

use roxmltree::{Document, ParsingOptions};
use xmltree::{Element, XMLNode};
use zip::ZipArchive;

use crate::{helpers::get_element_as_string, manifest::{self, fetch_manifest}, nav::find_nav::NavRef::{IncorrectNav, None}, spine::{manifest_items, manifest_items_with_property}};


mod tests;

#[derive(PartialEq, Debug)]
pub enum NavRef{
    None,
    CorrectNav(String),
    IncorrectNav(String),
    Ncx(String)
}


pub fn fix_incorrect_nav(opf: &str, error: &NavRef)->Result<String, Box<dyn error::Error>>{
    match error {
        IncorrectNav(href)=>{
            let mut root = Element::parse(opf.as_bytes())?;
            let  manifest = root.get_mut_child("manifest").ok_or("no manifest")?;
            if let Some(child) =child_by_attr_mut(manifest, "href", &href){
                child.attributes.insert("properties".into(), "nav".into());
            }else{
                return Err("child not found".into());
            }
            let text=get_element_as_string(&root)?;
            Ok(text)
        }
        _ => Ok(opf.to_string())
    }

}


pub fn find_nav_href(opf: &str, zip: &mut ZipArchive<File>)->Result<NavRef, Box<dyn error::Error>>{
    let property_items=manifest_items_with_property(opf, "nav").unwrap_or(HashMap::new());
    let navs=property_items.values().collect::<Vec<&String>>();
    let manifest_items=manifest_items(opf).unwrap_or(HashMap::new());

    if navs.len() == 1 {
        let path = percent_encoding::percent_decode_str(navs[0]).decode_utf8()?;

        if !zip.index_for_name(&path).is_none() {
            let res= verify_NavRef(navs[0], zip, true);
            if res.is_ok(){
                return res
            }
        }
    }

    if let Some(nav)=manifest_items.get("nav"){
        let res= verify_NavRef(nav, zip, false);
        if res.is_ok(){
            return res
        }
    }

    if let Some(ncx)=manifest_items.get("ncx"){
        let mut file=zip.by_path(&ncx);
        if file.is_err(){
            return Ok(None)
        }

        let mut text= String::new();
        file.unwrap().read_to_string(&mut text)?;
        if check_well_formed(&text).is_err(){
            return Ok(NavRef::None);
        }
        return Ok(NavRef::Ncx(ncx.to_owned()))
    }

    check_files(manifest_items, opf, zip)
}

fn child_by_attr_mut<'a>(
    parent: &'a mut Element,
    attr: &str,
    value: &str,
) -> Option<&'a mut Element> {
    parent
        .children
        .iter_mut()
        .filter_map(XMLNode::as_mut_element) // skip text/comment nodes
        .find(|e| e.attributes.get(attr).map(String::as_str) == Some(value))
}

pub(crate) fn check_well_formed(xml: &str) -> Result<(), roxmltree::Error> {
    let options = ParsingOptions {
        allow_dtd: true, // nav.xhtml usually has <!DOCTYPE html>
        ..Default::default()
    };
    Document::parse_with_options(xml, options)?;
    Ok(())
}


fn verify_NavRef(nav: &str, zip: &mut ZipArchive<File>, had_property: bool)->Result<NavRef, Box< dyn error::Error>>{
    let path = percent_encoding::percent_decode_str(nav).decode_utf8()?;
    let Ok(mut file)=zip.by_name(&path) else{
        return Err("not ok".into());
    };
    let mut text= String::new();
    file.read_to_string(&mut text)?;
    if !text.contains("epub:type=\"toc\""){
        return Err("not ok".into());
    }

    
    if check_well_formed(&text).is_ok(){
        if had_property{
            return Ok(NavRef::CorrectNav(nav.to_owned()))
        }else {
            return Ok(NavRef::IncorrectNav(nav.to_owned()))
        }
    }else{
        return Err("not ok".into());
    }
}


fn check_files(manifest_items: HashMap<String, String>, opf: &str, zip: &mut ZipArchive<File>)->Result<NavRef, Box< dyn error::Error>>{
    for (id,href) in manifest_items{
        let Ok(mut file) =zip.by_path(&href) else {continue;};
        let mut text= String::new();
        if file.read_to_string(&mut text).is_err() {
            continue;
        }
        if check_well_formed(&text).is_err(){
            continue;
        }

        if text.contains("epub:type=\"toc\""){
            return Ok(NavRef::IncorrectNav(href))
        }

        if text.contains("ncx") && href.contains("ncx") && opf.contains("application/x-dtbncx+xm"){
            return Ok(NavRef::Ncx(href.to_string()));
        }
    }

    return Ok(NavRef::None);
}