use std::{fs::File, io::SeekFrom};
use std::io::{Seek, Write};

use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::nav::find_nav::{find_nav_href, fix_incorrect_nav, nav_ref};

const NAV_DOC: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE html>
<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops">
<head><title>Table of Contents</title></head>
<body><nav epub:type="toc"><ol></ol></nav></body>
</html>"#;

const LANDMARKS_ONLY: &str = r#"<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops"><head/><body><nav epub:type="landmarks"><ol/></nav></body></html>"#;

const NESTED_NAV: &str = r#"<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops"><head/><body><section><nav epub:type="toc"><ol/></nav></section></body></html>"#;

const NCX_DOC: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<ncx xmlns="http://www.daisy.org/z3986/2005/ncx/" version="2005-1">
  <head/>
  <docTitle><text>Test Book</text></docTitle>
  <navMap>
    <navPoint id="navPoint-1" playOrder="1">
      <navLabel><text>Chapter 1</text></navLabel>
      <content src="chapter_0.xhtml"/>
    </navPoint>
  </navMap>
</ncx>"#;

const NCX_ITEM: &str =
    r#"<item id="ncx" href="toc.ncx" media-type="application/x-dtbncx+xml"/>"#;

pub fn make_zip(entries: &[(&str, &[u8])]) -> ZipArchive<File> {
    let file = tempfile::tempfile().unwrap();
    let mut writer = ZipWriter::new(file);

    for (name, content) in entries {
        writer
            .start_file(*name, SimpleFileOptions::default())
            .unwrap();
        writer.write_all(content).unwrap();
    }

    let mut file = writer.finish().unwrap();
    file.seek(SeekFrom::Start(0)).unwrap();

    ZipArchive::new(file).unwrap()
}

fn opf_with_manifest(create_items: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<package xmlns="http://www.idpf.org/2007/opf"
    xmlns:dc="http://purl.org/dc/elements/1.1/"
    version="3.0" unique-identifier="book-id">

    <metadata>
        <dc:identifier id="book-id">test-book</dc:identifier>
        <dc:title>Test Book</dc:title>
        <dc:language>en</dc:language>
    </metadata>

    <manifest>
        {create_items}
    </manifest>

    <spine>
    </spine>
</package>"#
    )
}

fn create_item(href: &str, properties: &str) -> String {
    format!(
        r#"<item id="x" href="{href}" media-type="application/xhtml+xml" properties="{properties}"/>"#
    )
}

fn find(create_items: &str, entries: &[(&str, &[u8])]) -> nav_ref {
    find_nav_href(&opf_with_manifest(create_items), &mut make_zip(entries)).unwrap()
}

fn correct(href: &str) -> nav_ref {
    nav_ref::CorrectNav(href.to_string())
}

fn incorrect(href: &str) -> nav_ref {
    nav_ref::IncorrectNav(href.to_string())
}

fn ncx(href: &str) -> nav_ref {
    nav_ref::Ncx(href.to_string())
}

mod finding_nothing {
    use super::*;

    #[test]
    fn empty_opf_returns_none() {
        let found = find_nav_href("", &mut make_zip(&[])).unwrap();

        assert_eq!(found, nav_ref::None);
    }

    #[test]
    fn opf_with_no_nav_returns_none() {
        let found = find(&create_item("chapter_0.xhtml", ""), &[("chapter_0.xhtml", b"test")]);

        assert_eq!(found, nav_ref::None);
    }

    #[test]
    fn malformed_nav_is_none() {
        let found = find(&create_item("nav.xhtml", "nav"), &[("nav.xhtml", b"test")]);

        assert_eq!(found, nav_ref::None);
    }

    #[test]
    fn nav_without_toc_is_not_a_nav() {
        let found = find(
            &create_item("nav.xhtml", "nav"),
            &[("nav.xhtml", LANDMARKS_ONLY.as_bytes())],
        );

        assert_eq!(found, nav_ref::None);
    }

    #[test]
    fn nav_missing_from_zip_is_none() {
        let found = find(
            &create_item("nav.xhtml", "nav"),
            &[("other.xhtml", NAV_DOC.as_bytes())],
        );

        assert_eq!(found, nav_ref::None);
    }

    #[test]
    fn ncx_missing_from_zip_is_none() {
        let found = find(NCX_ITEM, &[("other.xhtml", NCX_DOC.as_bytes())]);

        assert_eq!(found, nav_ref::None);
    }

    #[test]
    fn ncx_with_malformed_xml() {
        let found = find(NCX_ITEM, &[("toc.ncx", b"test")]);

        assert_eq!(found, nav_ref::None);
    }
}

mod finding_nav {
    use super::*;

    #[test]
    fn declared_nav_is_correct() {
        let found = find(&create_item("nav.xhtml", "nav"), &[("nav.xhtml", NAV_DOC.as_bytes())]);

        assert_eq!(found, correct("nav.xhtml"));
    }

    #[test]
    fn nav_id_without_property_is_incorrect() {
        let found = find(
            r#"<item id="nav" href="nav.xhtml" media-type="application/xhtml+xml"/>"#,
            &[("nav.xhtml", NAV_DOC.as_bytes())],
        );

        assert_eq!(found, incorrect("nav.xhtml"));
    }

    #[test]
    fn undeclared_nav_is_found_by_content() {
        let found = find(&create_item("wrong.xhtml", ""), &[("wrong.xhtml", NAV_DOC.as_bytes())]);

        assert_eq!(found, incorrect("wrong.xhtml"));
    }

    #[test]
    fn nav_is_found_among_several_properties() {
        let found = find(
            &create_item("nav.xhtml", "scripted nav"),
            &[("nav.xhtml", NAV_DOC.as_bytes())],
        );

        assert_eq!(found, correct("nav.xhtml"));
    }

    #[test]
    fn similar_property_name_is_not_nav() {
        let found = find(
            &create_item("a.xhtml", "navigation"),
            &[("a.xhtml", NAV_DOC.as_bytes())],
        );

        assert_eq!(found, incorrect("a.xhtml"));
    }

    #[test]
    fn declared_nav_beats_earlier_undeclared_nav() {
        let create_items = create_item("old.xhtml", "") + &create_item("nav.xhtml", "nav");
        let found = find(
            &create_items,
            &[
                ("old.xhtml", NAV_DOC.as_bytes()),
                ("nav.xhtml", NAV_DOC.as_bytes()),
            ],
        );

        assert_eq!(found, correct("nav.xhtml"));
    }

    #[test]
    fn toc_nested_in_section_is_found() {
        let found = find(
            &create_item("nav.xhtml", "nav"),
            &[("nav.xhtml", NESTED_NAV.as_bytes())],
        );

        assert_eq!(found, correct("nav.xhtml"));
    }

    #[test]
    fn encoded_href_in_subdirectory_is_found() {
        let href = "Text/Table%20Of%20Contents.xhtml";
        let found = find(
            &create_item(href, "nav"),
            &[("Text/Table Of Contents.xhtml", NAV_DOC.as_bytes())],
        );

        assert_eq!(found, correct(href));
    }
}

mod finding_ncx {
    use super::*;

    #[test]
    fn ncx_is_found() {
        let found = find(NCX_ITEM, &[("toc.ncx", NCX_DOC.as_bytes())]);

        assert_eq!(found, ncx("toc.ncx"));
    }

    #[test]
    fn ncx_with_arbitrary_id_is_found_by_type() {
        let found = find(
            r#"<item id="wrong" href="wrong.ncx" media-type="application/x-dtbncx+xml"/>"#,
            &[("wrong.ncx", NCX_DOC.as_bytes())],
        );

        assert_eq!(found, ncx("wrong.ncx"));
    }

    #[test]
    fn declared_nav_beats_ncx() {
        let items = NCX_ITEM.to_string() + &create_item("contents.xhtml", "nav");
        let found = find(
            &items,
            &[
                ("toc.ncx", NCX_DOC.as_bytes()),
                ("contents.xhtml", NAV_DOC.as_bytes()),
            ],
        );

        assert_eq!(found, correct("contents.xhtml"));
    }

    #[test]
    fn broken_nav_falls_back_to_ncx() {
        let items = create_item("nav.xhtml", "nav") + NCX_ITEM;
        let found = find(
            &items,
            &[("nav.xhtml", b"test"), ("toc.ncx", NCX_DOC.as_bytes())],
        );

        assert_eq!(found, ncx("toc.ncx"));
    }
}
mod fixing_nav {
    use super::*;

    fn assert_unchanged(error: nav_ref) {
        let opf = opf_with_manifest(&create_item("nav.xhtml", "nav"));

        assert_eq!(fix_incorrect_nav(&opf, error).unwrap(), opf);
    }

    #[test]
    fn correct_nav_does_nothing() {
        assert_unchanged(correct("nav.xhtml"));
    }

    #[test]
    fn ncx_does_nothing() {
        assert_unchanged(ncx("nav.xhtml"));
    }

    #[test]
    fn none_does_nothing() {
        assert_unchanged(nav_ref::None);
    }

    #[test]
    fn malformed_opf_returns_error() {
        assert!(fix_incorrect_nav("incorrect", incorrect("bla")).is_err());
    }

    #[test]
    fn incorrect_nav_gets_nav_property() {
        let opf = opf_with_manifest(
            r#"<item id="contents" href="contents.xhtml" media-type="application/xhtml+xml"/>"#,
        );

        let fixed = fix_incorrect_nav(&opf, incorrect("contents.xhtml")).unwrap();

        assert!(fixed.contains(r#"properties="nav""#), "opf: {fixed}");
    }
}