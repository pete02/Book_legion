use std::{error, fs::File};
use std::io::Write;
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::verifier::{helpers::read_file_to_text, nav::{find_nav::{NavRef, find_nav_href, fix_incorrect_nav}, gen_nav::generate_nav, toc_to_nav::convert_ncx_to_nav, verify::{ValidationErrors::Valid, verify}}};
#[cfg(test)]
mod tests;
mod toc_to_nav;
mod gen_nav;
mod find_nav;
mod verify;

pub fn validate_nav(opf: &str, zip: &mut ZipArchive<File>, write_archive: &mut ZipWriter<File>)->Result<(String,String),Box< dyn error::Error>>{
    let nav_ref=find_nav_href(opf, zip)?;
    let fixed_opf=fix_incorrect_nav(opf, &nav_ref)?;
    let mut nav_href=String::new();
    let nav=match nav_ref{
        NavRef::Ncx(href)=>{
            nav_href=href.clone();
            convert_ncx_to_nav(&read_file_to_text(zip, &href)?)?
        },
        NavRef::CorrectNav(href)=>{
            nav_href=href.clone();
            read_file_to_text(zip, &href)?
        },
        NavRef::IncorrectNav(href)=>{
            nav_href= href.clone();
            read_file_to_text(zip, &href)?
        },
        NavRef::None=>generate_nav(opf, zip)?
    };

    let verified=verify(&nav, &nav_href,zip)?;
    match verified {
        Valid(text)=>write_nav_to_zip(&nav_href, write_archive, text)?,
        _ => return Err(format!("Could not validate nav: {:?}",verified).into())
    }
    
    Ok((fixed_opf, nav_href))
}


fn write_nav_to_zip(
    href: &str,
    zip: &mut ZipWriter<File>,
    nav: String,
) -> Result<(), Box<dyn error::Error>> {
    let true_href;
    if href==""{
        true_href="nav.xhtml"
    }else{
        true_href=href;
    }

    zip.start_file(true_href, SimpleFileOptions::default())?;
    zip.write_all(nav.as_bytes())?;
    Ok(())
}