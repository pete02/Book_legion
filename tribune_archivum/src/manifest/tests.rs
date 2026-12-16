use super::*;

use std::{fs::File, io::Write};

use xmltree::Element;
use zip::{write::SimpleFileOptions, ZipArchive, ZipWriter};

/// Directory of the original OPF.
const OPF_DIR: &str = "EPUB/";

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\x00\x00\x00\x0DIHDR";
const CSS: &[u8] = b"body { margin: 0; }";
const XHTML: &[u8] = br#"<?xml version="1.0" encoding="UTF-8"?>
<html xmlns="http://www.w3.org/1999/xhtml"><head><title>t</title></head><body/></html>"#;
const UNKNOWN: &[u8] = b"unknown file format";

fn make_zip(files: &[(&str, &[u8])]) -> ZipArchive<File> {
    let mut writer = ZipWriter::new(tempfile::tempfile().unwrap());

    for (name, content) in files {
        writer.start_file(*name, SimpleFileOptions::default()).unwrap();
        writer.write_all(content).unwrap();
    }

    ZipArchive::new(writer.finish().unwrap()).unwrap()
}

fn item(id: &str, href: &str, media_type: &str) -> String {
    format!(r#"<item id="{id}" href="{href}" media-type="{media_type}"/>"#)
}

fn opf(items: &[String]) -> String {
    format!(
        r#"<package xmlns="http://www.idpf.org/2007/opf"><metadata/><manifest>{}</manifest><spine/></package>"#,
        items.concat()
    )
}

/// Each remaining item as "id href media-type", in document order.
fn entries(xml: &str) -> Vec<String> {
    let root = Element::parse(xml.as_bytes()).unwrap();

    root.get_child("manifest")
        .unwrap()
        .children
        .iter()
        .filter_map(|node| node.as_element())
        .filter(|element| element.name == "item")
        .map(|element| {
            ["id", "href", "media-type"]
                .map(|name| element.attributes[name].as_str())
                .join(" ")
        })
        .collect()
}

fn fix(opf_dir: &str, xml: &str, files: &[(&str, &[u8])]) -> String {
    fix_manifest(xml.to_string(), opf_dir, make_zip(files)).unwrap()
}

// ------------------------------------------------------------
// Relocation to the ZIP root
// ------------------------------------------------------------

#[test]
fn hrefs_are_rebased_to_zip_root() {
    let xml = opf(&[
        item("chapter", "Text/chapter.xhtml", "application/xhtml+xml"),
        item("style", "style.css", "text/css"),
        item("image", "images/a.png", "image/png"),
    ]);
    let files = &[
        ("EPUB/Text/chapter.xhtml", XHTML),
        ("EPUB/style.css", CSS),
        ("EPUB/images/a.png", PNG),
    ];

    assert_eq!(
        entries(&fix(OPF_DIR, &xml, files)),
        [
            "chapter EPUB/Text/chapter.xhtml application/xhtml+xml",
            "style EPUB/style.css text/css",
            "image EPUB/images/a.png image/png",
        ]
    );
}

#[test]
fn parent_components_are_resolved_when_rebasing() {
    let xml = opf(&[item("image", "../images/a.png", "image/png")]);
    let fixed = fix("EPUB/OPS/", &xml, &[("EPUB/images/a.png", PNG)]);

    assert_eq!(entries(&fixed), ["image EPUB/images/a.png image/png"]);
}

#[test]
fn rebased_directory_is_percent_encoded() {
    let xml = opf(&[item("image", "a.png", "image/png")]);
    let fixed = fix("My Book/", &xml, &[("My Book/a.png", PNG)]);

    assert_eq!(entries(&fixed), ["image My%20Book/a.png image/png"]);
}

#[test]
fn opf_already_at_root_keeps_hrefs() {
    let xml = opf(&[item("image", "images/a.png", "image/png")]);
    let fixed = fix("", &xml, &[("images/a.png", PNG)]);

    assert_eq!(entries(&fixed), ["image images/a.png image/png"]);
}

// ------------------------------------------------------------
// Combined pipeline
// ------------------------------------------------------------

fn broken_book() -> (String, [(&'static str, &'static [u8]); 4]) {
    let xml = opf(&[
        item("good", "good.png", "image/png"),
        r#"<item id="no_href" media-type="image/png"/>"#.to_string(),
        item("no_file", "nothing.png", "image/png"),
        item("duplicate", "./good.png", "image/png"),
        item("wrong_case", "COVER.png", "image/png"),
        item("wrong_type", "wrong.png", "image/jpeg"),
        item("unsupported", "script.js", "application/javascript"),
        item("remote", "https://example.com/a.png", "image/png"),
    ]);
    let files = [
        ("EPUB/good.png", PNG),
        ("EPUB/cover.png", PNG),
        ("EPUB/wrong.png", PNG),
        ("EPUB/script.js", UNKNOWN),
    ];

    (xml, files)
}

const REPAIRED: [&str; 3] = [
    "good EPUB/good.png image/png",
    "wrong_case EPUB/cover.png image/png",
    "wrong_type EPUB/wrong.png image/png",
];

#[test]
fn repairs_all_issues_together() {
    let (xml, files) = broken_book();

    assert_eq!(entries(&fix(OPF_DIR, &xml, &files)), REPAIRED);
}

#[test]
fn second_run_from_root_changes_nothing() {
    let (xml, files) = broken_book();

    let first = fix(OPF_DIR, &xml, &files);
    // The OPF now lives at the root.
    let second = fix("", &first, &files);

    assert_eq!(entries(&second), REPAIRED);
}

// ------------------------------------------------------------
// Preservation
// ------------------------------------------------------------

#[test]
fn other_attributes_and_sections_are_preserved() {
    let xml = opf(&[
        r#"<item id="cover" href="a.png" media-type="image/jpeg" properties="cover-image"/>"#
            .to_string(),
    ]);

    let fixed = fix(OPF_DIR, &xml, &[("EPUB/a.png", PNG)]);
    let root = Element::parse(fixed.as_bytes()).unwrap();
    let item = root
        .get_child("manifest")
        .unwrap()
        .get_child("item")
        .unwrap();

    assert_eq!(item.attributes["properties"], "cover-image");
    assert!(root.get_child("metadata").is_some());
    assert!(root.get_child("spine").is_some());
}

#[test]
fn empty_manifest_is_valid() {
    let fixed = fix(OPF_DIR, &opf(&[]), &[]);

    assert!(entries(&fixed).is_empty());
}

// ------------------------------------------------------------
// Errors
// ------------------------------------------------------------

#[test]
fn invalid_input_returns_error() {
    for xml in ["<package><manifest>", "<package/>"] {
        let result = fix_manifest(xml.to_string(), OPF_DIR, make_zip(&[]));

        assert!(result.is_err(), "xml: {xml}");
    }
}