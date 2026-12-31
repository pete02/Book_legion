use std::{error::Error, fs::File};

use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};


mod helpers;

mod archive;
mod package;
mod manifest;
mod spine;
mod nav;
mod cover;

mod library;


use std::io::Write;

use crate::verifier::{library::Metadata, package::Opf};


pub fn verify_epub(epub_path: &str) -> Result<library::Metadata, Box<dyn Error>> {
    let file = File::open(epub_path)?;
    let hash= archive::calculate_file_hash(&file)?;
    let mut zip = archive::verify_archive(file)?;
    let mut write_archive=create_write_archive(epub_path)?;

    let validated=validate(&mut zip, &mut write_archive)?;
    let opf=validated.opf;
    let excluded = vec![
        opf.path.clone(),
        validated.nav_path,
        validated.cover_path,
        "META-INF/container.xml".to_string()
    ];

    archive::copy_archive(
        &mut zip,
        &mut write_archive,
        &excluded,
    )?;

    write_to_zip(&mut write_archive, "package.opf", &opf.text)?;
    write_to_zip(&mut write_archive, "META-INF/container.xml", &generate_container("package.opf"))?;
    write_archive.finish()?;

    let extracted=library::extract_metadata(&opf.text)?;
    let mut meta= Metadata::generate_metadata(extracted)?;
    meta.opf_path="package.opf".to_owned();
    meta.file_hash=hash;
    Ok(meta)
}

struct Validation{
    opf: Opf,
    nav_path: String,
    cover_path: String
}

fn validate(zip: &mut ZipArchive<File>, write_archive:&mut ZipWriter<File> )->Result<Validation, Box<dyn Error>>{
    let mut opf = package::validate_package( zip)?;
    opf.text = manifest::fix_manifest(opf.text, &opf.path, zip)?;
    opf.text = spine::fix_spine(opf.text)?;

    let (nav_text, nav_path) =nav::validate_nav(&opf.text, zip, write_archive)?;
    opf.text = nav_text;

    let (cover_text, cover_path) =cover::validate_cover(&opf.text, zip, write_archive)?;
    opf.text = cover_text;
    Ok(Validation { opf, nav_path, cover_path })
}   



fn generate_container(path: &str)->String{
    format!(r#"<?xml version="1.0"?>
<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
   <rootfiles>
      <rootfile full-path="{path}" media-type="application/oebps-package+xml"/>
   </rootfiles>
</container>
    "#)
}

fn write_to_zip(zip:&mut ZipWriter<File>, path:&str, content:&str)->Result<(),Box<dyn Error>>{
    zip.start_file(path, SimpleFileOptions::default())?;
    zip.write_all(content.as_bytes())?;
    Ok(())
}

fn create_write_archive(epub_path: &str)->Result<ZipWriter<File>, Box<dyn Error>>{
    let output_path = format!("{epub_path}.tmp");
    let output_file = File::create(&output_path)?;
    let write_archive = ZipWriter::new(output_file);

    Ok(write_archive)
}