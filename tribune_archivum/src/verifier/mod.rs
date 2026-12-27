use std::{error::Error, fs::File};

use zip::{ZipWriter, write::SimpleFileOptions};


mod helpers;

mod archive;
mod package;
mod manifest;
mod spine;
mod nav;
mod cover;

mod library;

use std::io::Write;

use crate::verifier::library::Metadata;


pub fn verify_epub(epub_path: &str) -> Result<library::Metadata, Box<dyn Error>> {
    let file = File::open(epub_path)?;
    let mut zip = archive::verify_archive(file)?;

    let output_path = format!("{epub_path}.tmp");
    let output_file = File::create(&output_path)?;
    let mut write_archive = ZipWriter::new(output_file);

    let mut opf = package::validate_package(&mut zip)?;

    opf.text = manifest::fix_manifest(opf.text, &opf.path, &mut zip)?;
    opf.text = spine::fix_spine(opf.text)?;

    let (nav_text, nav_path) =
        nav::validate_nav(&opf.text, &mut zip, &mut write_archive)?;
    opf.text = nav_text;

    let (cover_text, cover_path) =cover::validate_cover(&opf.text, &mut zip, &mut write_archive)?;
    opf.text = cover_text;

    let excluded = vec![
        opf.path.clone(),
        nav_path,
        cover_path,
    ];

    archive::copy_archive(
        &mut zip,
        &mut write_archive,
        &excluded,
    )?;

    write_archive.start_file("package.opf",SimpleFileOptions::default(),)?;
    write_archive.write_all(opf.text.as_bytes())?;

    let file=write_archive.finish()?;
    

    let extracted=library::extract_metadata(&opf.text)?;
    let mut meta= Metadata::generate_metadata(extracted)?;

    meta.opf_path="package.opf".to_owned();
    meta.file_hash=archive::calculate_file_hash(file)?;

    Err("".into())
}
