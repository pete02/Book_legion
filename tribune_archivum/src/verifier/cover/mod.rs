use std::{error, fs::File, io::Write, path::Path};

use xmltree::Element;
use zip::{write::SimpleFileOptions, CompressionMethod, ZipArchive, ZipWriter};

use crate::verifier::helpers::get_element_as_string;

use cover_image::{into_valid_cover, CoverImage};

mod cover_image;
mod locate;
mod opf;
mod placeholder;
#[cfg(test)]
mod tests;
mod zip_entry;

const PLACEHOLDER_HREF: &str = "cover.png";

pub fn validate_cover(
    opf: &str,
    zip: &mut ZipArchive<File>,
    write_archive: &mut ZipWriter<File>,
) -> Result<(String,String), Box<dyn error::Error>> {
    let mut package = Element::parse(opf.as_bytes())?;
    if package.get_child("manifest").is_none() {
        return Err("OPF has no manifest".into());
    }

    let (source_href, image) = match existing_cover(&package, zip) {
        Some(found) => found,
        None => (
            PLACEHOLDER_HREF.to_string(),
            placeholder::render(&opf::book_title(&package))?,
        ),
    };
    let href = if image.converted {
        with_png_extension(&source_href)
    } else {
        source_href
    };

    opf::install_cover(&mut package, &href, image.media_type);
    write_cover_to_zip(write_archive, &href, &image.bytes)?;
    Ok((get_element_as_string(&package)?, href))
}

fn existing_cover(
    package: &Element,
    zip: &mut ZipArchive<File>,
) -> Option<(String, CoverImage)> {
    let href = locate::find_cover_href(package, zip)?;
    let image = zip_entry::read_entry(zip, &href).and_then(into_valid_cover)?;
    Some((href, image))
}

fn with_png_extension(href: &str) -> String {
    Path::new(href)
        .with_extension("png")
        .to_string_lossy()
        .into_owned()
}

fn write_cover_to_zip(
    zip: &mut ZipWriter<File>,
    href: &str,
    bytes: &[u8],
) -> Result<(), Box<dyn error::Error>> {
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    zip.start_file(zip_entry::entry_name(href), options)?;
    zip.write_all(bytes)?;
    Ok(())
}