use std::{
    io::{Seek, SeekFrom, Write},
    fs::File,
};

use zip::{
    ZipArchive,
    ZipWriter,
    write::{SimpleFileOptions},
};

use crate::verifier::nav::gen_nav::generate_nav;

fn gen_html(name: &str, tag: &str) -> Vec<u8> {
    format!("<html><body><{tag}>{name}</{tag}></body></html>")
        .into_bytes()
}

pub fn make_epub(chapters: &[&[u8]]) -> (String, ZipArchive<File>) {
    let file = tempfile::tempfile().unwrap();
    let mut writer = ZipWriter::new(file);

    let stored = SimpleFileOptions::default();

    let compressed = SimpleFileOptions::default();

    // EPUB requires mimetype to be the first entry and uncompressed.
    writer.start_file("mimetype", stored).unwrap();
    writer.write_all(b"application/epub+zip").unwrap();

    // Container document.
    writer.start_file("META-INF/container.xml", compressed).unwrap();
    writer.write_all(br#"<?xml version="1.0" encoding="UTF-8"?>
<container version="1.0"
    xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
    <rootfiles>
        <rootfile full-path="content.opf" media-type="application/oebps-package+xml"/>
    </rootfiles>
</container>"#).unwrap();

    // Generate manifest and spine.
    let mut manifest = String::new();
    let mut spine = String::new();

    for (i, _) in chapters.iter().enumerate() {
        manifest.push_str(&format!(
            r#"<item id="chapter{i}" href="chapter_{i}.xhtml"
                media-type="application/xhtml+xml"/>"#
        ));

        spine.push_str(&format!(
            r#"<itemref idref="chapter{i}"/>"#
        ));
    }

    let opf = format!(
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
        {manifest}
    </manifest>

    <spine>
        {spine}
    </spine>
</package>"#
    );

    writer.start_file("content.opf", compressed).unwrap();
    writer.write_all(opf.as_bytes()).unwrap();

    // Add chapters.
    for (i, chapter) in chapters.iter().enumerate() {
        writer
            .start_file(format!("chapter_{i}.xhtml"), compressed)
            .unwrap();

        writer.write_all(chapter).unwrap();
    }

    let mut file = writer.finish().unwrap();
    file.seek(SeekFrom::Start(0)).unwrap();

    (opf,ZipArchive::new(file).unwrap())
}


#[test]
fn generate_nav_from_empty_is_ok(){
    let (opf,mut zip) = make_epub(&[]);

    let empty_nav=generate_nav(&opf, &mut zip);
    assert!(empty_nav.is_ok())
}

#[test]
fn generate_nav_from_empty_contains_nav_structure(){
    let (opf,mut zip) = make_epub(&[]);

    let empty_nav=generate_nav(&opf, &mut zip);
    assert!(empty_nav.is_ok());
    let nav=empty_nav.unwrap();

    assert_eq!(nav,r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE html>
<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops">
<head><title>Table of Contents</title></head>
<body>
<nav epub:type="toc"><ol></ol></nav>
</body>
</html>
"#)
}


#[test]
fn generates_nav_without_title_as_number() {
    let chapter_one = gen_html("Chapter One", "span");

    let (opf,mut zip) = make_epub(&[
        &chapter_one,
    ]);

    // Parse the manifest and call generate_nav here.
    let nav=generate_nav(&opf, &mut zip);
    assert!(nav.is_ok());
    let nav_text=nav.unwrap();
    assert!(nav_text.contains(r#"<a href="chapter_0.xhtml">1</a>"#))
}

#[test]
fn generates_nav_with_multiple_items_without_title_as_number() {
    let chapter_one = gen_html("Chapter One", "span");
    let chapter_two = gen_html("Chapter Two", "span");

    let (opf,mut zip) = make_epub(&[
        &chapter_one,
        &chapter_two
    ]);

    // Parse the manifest and call generate_nav here.
    let nav=generate_nav(&opf, &mut zip);
    assert!(nav.is_ok());
    let nav_text=nav.unwrap();
    assert!(nav_text.contains(r#"<a href="chapter_0.xhtml">1</a>"#));
    assert!(nav_text.contains(r#"<a href="chapter_1.xhtml">2</a>"#))
}



#[test]
fn pulls_chapter_name_from_title() {
    let chapter_one = gen_html("Chapter One", "h1");

    let (opf,mut zip) = make_epub(&[
        &chapter_one,
    ]);

    // Parse the manifest and call generate_nav here.
    let nav=generate_nav(&opf, &mut zip);
    assert!(nav.is_ok());

    let nav_text=nav.unwrap();
    assert!(nav_text.contains(r#"<a href="chapter_0.xhtml">Chapter One</a>"#));
}



#[test]
fn works_on_all_titles() {
    let titles = [
        ("Chapter One", "h1"),
        ("Chapter Two", "h2"),
        ("Chapter Three", "h3"),
        ("Chapter Four", "h4"),
        ("Chapter Five", "h5"),
        ("Chapter Six", "h5"),
    ];


    let entries: Vec<Vec<u8>> = titles
    .map(|n| gen_html(n.0, n.1))
    .into();

    let entries: Vec<&[u8]> = entries.iter()
        .map(|v| v.as_slice())
        .collect();


    let (opf,mut zip) = make_epub(&entries);

    // Parse the manifest and call generate_nav here.
    let nav=generate_nav(&opf, &mut zip);
    assert!(nav.is_ok());

    let nav_text=nav.unwrap();
    

    for title in titles{
        assert!(nav_text.contains(title.0))
    }
    
}

#[test]
fn uses_first_heading() {
    let html = br#"
    <html><body>
        <h2>First heading</h2>
        <h1>Second heading</h1>
    </body></html>
    "#;

    let (opf, mut zip) = make_epub(&[html]);

    let nav = generate_nav(&opf, &mut zip).unwrap();

    assert!(nav.contains(">First heading</a>"));
    assert!(!nav.contains("Second heading"));
}

#[test]
fn empty_heading_falls_back_to_number() {
    let html = gen_html("", "h1");

    let (opf, mut zip) = make_epub(&[&html]);

    let nav = generate_nav(&opf, &mut zip).unwrap();
    
    assert!(nav.contains(r#"<a href="chapter_0.xhtml">1</a>"#));
}

#[test]
fn missing_body_falls_back_to_number() {
    let html = b"<html><h1>Chapter One</h1></html>";

    let (opf, mut zip) = make_epub(&[html]);

    let nav = generate_nav(&opf, &mut zip).unwrap();

    assert!(nav.contains(r#"<a href="chapter_0.xhtml">1</a>"#));
}

#[test]
fn extracts_heading_with_nested_markup() {
    let html = br#"
    <html><body>
        <h1>Chapter <em>One</em></h1>
    </body></html>
    "#;

    let (opf, mut zip) = make_epub(&[html]);

    let nav = generate_nav(&opf, &mut zip).unwrap();
    assert!(nav.contains(">Chapter One</a>"));
}