use std::{collections::HashMap, error, fs::File, io::Read};

use zip::ZipArchive;

use crate::spine::{manifest_items, manifest_items_with_property};


mod tests;

#[derive(PartialEq, Debug)]
enum nav_ref{
    None,
    CorrectNav(String),
    IncorrectNav(String),
    Ncx(String)
}

pub fn find_nav_href(opf: &str, zip: &mut ZipArchive<File>)->Result<nav_ref, Box<dyn error::Error>>{
    let property_items=manifest_items_with_property(opf, "nav").unwrap_or(HashMap::new());
    if let Some(nav)=property_items.get("nav"){
        return Ok(nav_ref::CorrectNav(nav.to_owned()))
    }else{
        let nav=property_items.values().collect::<Vec<&String>>();
        if nav.len()==1{
            return Ok(nav_ref::IncorrectNav(nav[0].to_owned()))
        }
    }

    let manifest_items=manifest_items(opf).unwrap_or(HashMap::new());

    if let Some(nav)=manifest_items.get("nav"){
        return Ok(nav_ref::CorrectNav(nav.to_owned()))
    }

    if let Some(ncx)=manifest_items.get("ncx"){
        return Ok(nav_ref::Ncx(ncx.to_owned()))
    }

    for (id,href) in manifest_items{
        let Ok(mut file) =zip.by_path(&href) else {continue;};
        let mut text= String::new();
        if file.read_to_string(&mut text).is_err() {
            continue;
        }

        if text.contains("epub:type"){
            return Ok(nav_ref::IncorrectNav(href))
        }

        if text.contains("ncx") && href.contains("ncx") && opf.contains("application/x-dtbncx+xm"){
            return Ok(nav_ref::Ncx(href.to_string()));
        }
    }

    return  Ok(nav_ref::None)
}