use zip::ZipArchive;

use crate::{helpers::test_helpers::make_zip, package::validate_container};

fn create_root_file(path: &str) -> Vec<u8> {
    format!(r#"<?xml version="1.0"?>
<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
   <rootfiles>
      <rootfile full-path="{path}"  media-type="application/oebps-package+xml"/>
   </rootfiles>
</container>"#)
    .into_bytes()
}

mod package{
    use super::*;

    #[test]
    fn empty_zip_returns_error(){
        let zip=make_zip(&[]);
        assert!(validate_container(zip).is_err())
    }


    #[test]
    fn zip_without_container_file_returns_error(){
        let zip=make_zip(&[("test", b"test")]);
        assert!(validate_container(zip).is_err())
    }  

    #[test]
    fn zip_with_empty_path_type_returns_error(){
        let zip=make_zip(&[("META-INF/container.xml", b"test")]);
        assert!(validate_container(zip).is_err())
    }

    #[test]
    fn empty_path_returns_error(){
        let zip=make_zip(&[("META-INF/container.xml", &create_root_file(""))]);
        assert!(validate_container(zip).is_err())
    }


    #[test]
    fn good_path_returns_ok(){
        let zip=make_zip(&[("META-INF/container.xml", &create_root_file("good.opf"))]);
        let path=validate_container(zip);
        assert!(path.is_ok(),"error: {}", path.unwrap_err());
        assert_eq!(path.unwrap(), "good.opf")
    }


    #[test]
    fn escaping_path_returns_error(){
        let zip=make_zip(&[("META-INF/container.xml", &create_root_file("../bad.opf"))]);
        let path=validate_container(zip);
        assert!(path.is_err(),"error, found path: {}", path.unwrap ());
    }
} 