use std::{error, fs::File, io::Read};

use xmltree::Element;
use zip::ZipArchive;

pub fn get_element_as_string(root: &Element)->Result<String, Box<dyn error::Error>>{
    let mut output = Vec::new();
    root.write(&mut output)?;
    Ok(String::from_utf8(output)?)
}


pub fn read_file_to_text(zip: &mut ZipArchive<File>, href: &str)->Result<String, Box<dyn error::Error>>{
    let mut file=zip.by_name(href)?;
    let mut text= String::new();
    file.read_to_string(&mut text)?;

    Ok(text)
}