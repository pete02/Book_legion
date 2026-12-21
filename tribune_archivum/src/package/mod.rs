use std::{error::Error, fs::File, path::{Component, Path}};
use xmltree::Element;
use zip::ZipArchive;

use crate::helpers::{build_absolute_opf_path, read_file_to_text};
mod tests;


pub fn validate_document(zip: ZipArchive<File>)->Result<String, Box<dyn Error>>{


    Err("unimplemented".into())
}


fn validate_container(mut zip:ZipArchive<File>)->Result<String, Box<dyn Error>>{
    let text=read_file_to_text(&mut zip, "META-INF/container.xml")?;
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
