use std::{error::Error, fs::File};
use xmltree::{Element, XMLNode};
use zip::ZipArchive;

use crate::verifier::helpers::{build_absolute_opf_path, read_file_to_text};
mod tests;

pub struct Opf{
    pub path: String,
    pub text: String
}

pub fn validate_package(zip: &mut ZipArchive<File>)->Result<Opf, Box<dyn Error>>{
    let path=validate_container(zip)?;
    let text=validate_opf(zip, &path)?;

    let opf=Opf{
        path,
        text
    };
    Ok(opf)
}


fn validate_container(zip:&mut ZipArchive<File>)->Result<String, Box<dyn Error>>{
    let text=read_file_to_text(zip, "META-INF/container.xml")?;
    let root=Element::parse(text.as_bytes())?;


    let Some(rootfiles)= root.get_child("rootfiles") else{
        return Err("did not find rootfiles".into());
    };

    if rootfiles.children.len() != 1{
        return Err("incorrect numbe of rootfiles".into());
    }

    let Some(rootfile)=rootfiles.get_child("rootfile") else{
        return Err("issue in getting rootfile".into());
    };

    let Some(path)=rootfile.attributes.get("full-path") else{
        return Err("Path not found".into());
    };

    if path.len()==0{
        return Err("path is empty".into())
    }
    let Some(checked)=build_absolute_opf_path("", path)else{
        return Err("could not normalize path".into());
    };

    Ok(checked)
}


fn validate_opf(zip: &mut ZipArchive<File>, opf_path:&str)->Result<String, Box<dyn Error>>{
    let text=read_file_to_text(zip, opf_path)?;
    let mut package=Element::parse(text.as_bytes())?;
    if package.name !="package" {
        return Err("package not found".into());
    }

    if package.get_child("manifest").is_none(){
        return Err("manifest not found".into());
    }

    if package.get_child("spine").is_none(){
        return Err("spine not found".into());
    }
    
    merge_children(&mut package, "manifest");
    merge_children(&mut package, "spine");

    Ok(text)
}


fn merge_children(element: &mut Element, child:&str){
    let mut matches = element
        .children
        .iter_mut()
        .filter_map(XMLNode::as_mut_element)
        .filter(|e| e.name == child);


    let Some(master)=matches.next()else{
        return;
    };
    for el in matches{
        master.children.append(&mut el.children);
    }

    let mut seen = false;
    element.children.retain(|n| {
        if n.as_element().is_some_and(|e| e.name == child) {
            !std::mem::replace(&mut seen, true)
        } else {
            true
        }
    });
}