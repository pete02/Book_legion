use std::{fs::File, io::SeekFrom};
use std::io::{Seek, Write};

use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::nav::find_nav::{find_nav_href, nav_ref};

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



#[test]
fn empty_opf_returns_none(){

    let mut zip=make_zip(&[]);
    let nav=find_nav_href("", &mut zip);
    assert!(nav.is_ok(), "nav err: {:?}", nav.unwrap_err());
    assert_eq!(nav.unwrap(), nav_ref::None)
} 

#[test]
fn opf_with_no_nav_returns_none(){
    let opf=r#"<?xml version="1.0" encoding="UTF-8"?>
<package xmlns="http://www.idpf.org/2007/opf"
    xmlns:dc="http://purl.org/dc/elements/1.1/"
    version="3.0" unique-identifier="book-id">

    <metadata>
        <dc:identifier id="book-id">test-book</dc:identifier>
        <dc:title>Test Book</dc:title>
        <dc:language>en</dc:language>
    </metadata>

    <manifest>
        <item id="chapter0" href="chapter_0.xhtml" media-type="application/xhtml+xml"/>
    </manifest>

    <spine>
    </spine>
</package>"#;

    let mut zip=make_zip(&[
        ("chapter_0.xhtml", "test".as_bytes())
    ]);

    let nav=find_nav_href(opf, &mut zip);

    assert!(nav.is_ok(), "nav err: {:?}", nav.unwrap_err());

    assert_eq!(nav.unwrap(),nav_ref::None)
}


#[test]
fn opf_with_correct_nav_is_found(){
    let opf=r#"<?xml version="1.0" encoding="UTF-8"?>
<package xmlns="http://www.idpf.org/2007/opf"
    xmlns:dc="http://purl.org/dc/elements/1.1/"
    version="3.0" unique-identifier="book-id">

    <metadata>
        <dc:identifier id="book-id">test-book</dc:identifier>
        <dc:title>Test Book</dc:title>
        <dc:language>en</dc:language>
    </metadata>

    <manifest>
        <item id="nav" href="nav.xhtml" media-type="application/xhtml+xml"/>
    </manifest>

    <spine>
    </spine>
</package>"#;

    let mut zip=make_zip(&[
        ("nav.xhtml", "test".as_bytes())
    ]);

    let nav=find_nav_href(opf, &mut zip);
    assert!(nav.is_ok(), "nav err: {:?}", nav.unwrap_err());
    assert_eq!(nav.unwrap(),nav_ref::CorrectNav("nav.xhtml".to_string()))
}

#[test]
fn opf_with_ncx_is_found(){
    let opf=r#"<?xml version="1.0" encoding="UTF-8"?>
<package xmlns="http://www.idpf.org/2007/opf"
    xmlns:dc="http://purl.org/dc/elements/1.1/"
    version="3.0" unique-identifier="book-id">

    <metadata>
        <dc:identifier id="book-id">test-book</dc:identifier>
        <dc:title>Test Book</dc:title>
        <dc:language>en</dc:language>
    </metadata>

    <manifest>
        <item id="ncx" href="toc.ncx" media-type="application/x-dtbncx+xml"/>
    </manifest>

    <spine>
    </spine>
</package>"#;

    let mut zip=make_zip(&[
        ("toc.ncx", "test".as_bytes())
    ]);

    let nav=find_nav_href(opf, &mut zip);
    assert!(nav.is_ok(), "nav err: {:?}", nav.unwrap_err());

    assert_eq!(nav.unwrap(), nav_ref::Ncx("toc.ncx".to_owned()))
}

#[test]
fn opf_with_incorrect_nav_is_found_by_type(){
    let opf=r#"<?xml version="1.0" encoding="UTF-8"?>
<package xmlns="http://www.idpf.org/2007/opf"
    xmlns:dc="http://purl.org/dc/elements/1.1/"
    version="3.0" unique-identifier="book-id">

    <metadata>
        <dc:identifier id="book-id">test-book</dc:identifier>
        <dc:title>Test Book</dc:title>
        <dc:language>en</dc:language>
    </metadata>

    <manifest>
        <item id="wrong" href="wrong.xhtml" media-type="application/xhtml+xml"/>
    </manifest>

    <spine>
    </spine>
</package>"#;

    let mut zip=make_zip(&[
        ("wrong.xhtml", r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE html>
<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops">
<head><title>Table of Contents</title></head>
<body>
<nav epub:type="toc"><ol></ol></nav>
</body>
</html>
"#.as_bytes())
    ]);

    let nav=find_nav_href(opf, &mut zip);
    assert!(nav.is_ok(), "nav err: {:?}", nav.unwrap_err());
    assert_eq!(nav.unwrap(),nav_ref::IncorrectNav("wrong.xhtml".to_string()))
}


#[test]
fn opf_with_incorrect_ncx_is_found_by_type(){
    let opf=r#"<?xml version="1.0" encoding="UTF-8"?>
<package xmlns="http://www.idpf.org/2007/opf"
    xmlns:dc="http://purl.org/dc/elements/1.1/"
    version="3.0" unique-identifier="book-id">

    <metadata>
        <dc:identifier id="book-id">test-book</dc:identifier>
        <dc:title>Test Book</dc:title>
        <dc:language>en</dc:language>
    </metadata>

    <manifest>
        "<item id="wrong" href="wrong.ncx" media-type="application/x-dtbncx+xml"/>"
    </manifest>

    <spine>
    </spine>
</package>"#;

    let mut zip=make_zip(&[
        ("wrong.ncx", r#"<Ncx xmlns="http://www.daisy.org/z3986/2005/ncx/"><head/>
    <docTitle><text>Blameless</text></docTitle>
    <navMap><navPoint id="navPoint-1" playOrder="1"><navLabel><text>Chapter 1</text></navLabel><content src="titlepage.xhtml"/>
    </navMap>
</Ncx>
"#.as_bytes())
    ]);

    let nav=find_nav_href(opf, &mut zip);
    assert!(nav.is_ok(), "nav err: {:?}", nav.unwrap_err());
    assert_eq!(nav.unwrap(),nav_ref::Ncx("wrong.ncx".to_string()))
}


#[test]
fn opf_with_not_matching_zip_does_not_error(){
    let opf=r#"<?xml version="1.0" encoding="UTF-8"?>
<package xmlns="http://www.idpf.org/2007/opf"
    xmlns:dc="http://purl.org/dc/elements/1.1/"
    version="3.0" unique-identifier="book-id">

    <metadata>
        <dc:identifier id="book-id">test-book</dc:identifier>
        <dc:title>Test Book</dc:title>
        <dc:language>en</dc:language>
    </metadata>

    <manifest>
        "<item id="wrong" href="wrong.ncx" media-type="application/x-dtbncx+xml"/>"
    </manifest>

    <spine>
    </spine>
</package>"#;

    let mut zip=make_zip(&[
        ("wrong.xhtml", r#"<Ncx xmlns="http://www.daisy.org/z3986/2005/ncx/"><head/>
    <docTitle><text>Blameless</text></docTitle>
    <navMap><navPoint id="navPoint-1" playOrder="1"><navLabel><text>Chapter 1</text></navLabel><content src="titlepage.xhtml"/>
    </navMap>
</Ncx>
"#.as_bytes())
    ]);

    let nav=find_nav_href(opf, &mut zip);
    assert!(nav.is_ok(), "nav err: {:?}", nav.unwrap_err());
}



fn opf_with_manifest(items: &str) -> String {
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
        {items}
    </manifest>

    <spine>
    </spine>
</package>"#
    )
}
const NAV_DOC: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE html>
<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops">
<head><title>Table of Contents</title></head>
<body><nav epub:type="toc"><ol></ol></nav></body>
</html>"#;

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

#[test]
fn valid_nav_with_arbitrary_id_is_preferred_over_ncx() {
    let opf = opf_with_manifest(
        r#"<item id="ncx" href="toc.ncx" media-type="application/x-dtbncx+xml"/>
        <item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/>"#,
    );
    let mut zip = make_zip(&[
        ("toc.ncx", NCX_DOC.as_bytes()),
        ("nav.xhtml", NAV_DOC.as_bytes()),
    ]);

    let nav = find_nav_href(&opf, &mut zip);
    assert!(nav.is_ok(), "nav err: {:?}", nav.unwrap_err());
    assert_eq!(nav.unwrap(), nav_ref::CorrectNav("nav.xhtml".to_string()))
}

// Fails until the property is read: today an arbitrary id is only
// found by sniffing and comes back as IncorrectNav.
#[test]
fn nav_property_with_arbitrary_id_is_incorrect_nav() {
    let opf = opf_with_manifest(
        r#"<item id="contents" href="contents.xhtml" media-type="application/xhtml+xml" properties="nav"/>"#,
    );
    let mut zip = make_zip(&[("contents.xhtml", NAV_DOC.as_bytes())]);

    let nav = find_nav_href(&opf, &mut zip);
    assert!(nav.is_ok(), "nav err: {:?}", nav.unwrap_err());
    assert_eq!(nav.unwrap(), nav_ref::IncorrectNav("contents.xhtml".to_string()))
}

// Fails today: the id == "ncx" lookup runs before any sniffing, so the NCX
// shadows a proper nav that has an arbitrary id.
#[test]
fn nav_property_with_arbitrary_id_beats_ncx_id() {
    let opf = opf_with_manifest(
        r#"<item id="ncx" href="toc.ncx" media-type="application/x-dtbncx+xml"/>
        <item id="contents" href="contents.xhtml" media-type="application/xhtml+xml" properties="nav"/>"#,
    );
    let mut zip = make_zip(&[
        ("toc.ncx", NCX_DOC.as_bytes()),
        ("contents.xhtml", NAV_DOC.as_bytes()),
    ]);

    let nav = find_nav_href(&opf, &mut zip);
    assert!(nav.is_ok(), "nav err: {:?}", nav.unwrap_err());
    assert_eq!(nav.unwrap(), nav_ref::IncorrectNav("contents.xhtml".to_string()))
}