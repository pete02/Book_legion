use zip::ZipArchive;

use std::error::Error;
use std::fs::File;

pub mod href;
mod media_type;
mod tests;



pub fn fix_manifest(
    mut manifest_string: String,
    opf_path: &str,
    mut zip: ZipArchive<File>,
) -> Result<String, Box<dyn Error>> {

    let opf_dir=opf_path.replace("package.opf", "");
    let href_errors= href::validate_element_hrefs(&manifest_string, &opf_dir, &mut zip)?;
    if href_errors.len() > 0{
        manifest_string=href::fix_element_hrefs(&manifest_string, href_errors)?;
    }
    let media_type_errors=media_type::validate_allowed_media_type(&manifest_string, &opf_dir, &mut zip)?;
    if media_type_errors.len() > 0{
        manifest_string= media_type::fix_element_types(&manifest_string, media_type_errors)?;
    }

    Ok(manifest_string)
}

