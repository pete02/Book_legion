
use super::*;

use std::{
    error::Error,
    fs::File,
    io::Write,
};

use tempfile::TempDir;
use xmltree::Element;
use zip::{
    write::SimpleFileOptions,
    ZipArchive,
    ZipWriter,
};

const OPF_PATH: &str = "EPUB/package.opf";

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\
    \x00\x00\x00\x0DIHDR\
    \x00\x00\x00\x01\x00\x00\x00\x01\
    \x08\x06\x00\x00\x00";

const GIF: &[u8] = b"GIF89a";

const UNKNOWN: &[u8] = b"unknown file format";

fn create_zip(
    files: &[(&str, &[u8])],
) -> Result<(TempDir, ZipArchive<File>), Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("test.epub");

    let file = File::create(path)?;
    let mut zip = ZipWriter::new(file);

    for (name, content) in files {
        zip.start_file(*name, SimpleFileOptions::default())?;
        zip.write_all(content)?;
    }

    zip.finish()?;

    let archive = ZipArchive::new(
        File::open(dir.path().join("test.epub"))?
    )?;

    Ok((dir, archive))
}

fn run_fix(
    xml: &str,
    files: &[(&str, &[u8])],
) -> Result<String, Box<dyn Error>> {
    let (_dir, zip) = create_zip(files)?;

    fix_manifest(xml.to_string(), OPF_PATH, zip)
}

fn item(
    id: &str,
    href: &str,
    media_type: &str,
) -> String {
    format!(
        r#"<item id="{id}" href="{href}" media-type="{media_type}"/>"#
    )
}

fn opf(items: &[String]) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
        <package xmlns="http://www.idpf.org/2007/opf">
            <manifest>{}</manifest>
        </package>"#,
        items.join("\n")
    )
}

fn parse(xml: &str) -> Element {
    Element::parse(xml.as_bytes()).unwrap()
}

fn manifest(xml: &str) -> &Element {
    // Use this helper only when inspecting the parsed document
    unreachable!()
}

fn assert_same_xml(left: &str, right: &str) {
    assert_eq!(
        parse(left),
        parse(right),
        "XML documents differ structurally"
    );
}

// ------------------------------------------------------------
// Basic behaviour
// ------------------------------------------------------------

#[test]
fn valid_manifest_is_unchanged() {
    let original = opf(&[
        item("image", "images/image.png", "image/png"),
        item("animation", "images/animation.gif", "image/gif"),
    ]);

    let files = &[
        ("EPUB/images/image.png", PNG),
        ("EPUB/images/animation.gif", GIF),
    ];

    let fixed = run_fix(&original, files).unwrap();

    assert_same_xml(&original, &fixed);
}

#[test]
fn empty_manifest_is_valid() {
    let original = opf(&[]);

    let fixed = run_fix(&original, &[]).unwrap();

    assert_same_xml(&original, &fixed);
}

// ------------------------------------------------------------
// HREF validation and repair
// ------------------------------------------------------------

#[test]
fn missing_href_is_removed() {
    let original = opf(&[
        item("good", "image.png", "image/png"),
        r#"<item id="missing" media-type="image/png"/>"#.to_string(),
    ]);

    let files = &[
        ("EPUB/image.png", PNG),
    ];

    let fixed = run_fix(&original, files).unwrap();

    assert!(fixed.contains("good"));
    assert!(!fixed.contains("missing"));
}

#[test]
fn unresolvable_href_is_removed() {
    let original = opf(&[
        item("good", "image.png", "image/png"),
        item("missing", "does-not-exist.png", "image/png"),
    ]);

    let files = &[
        ("EPUB/image.png", PNG),
    ];

    let fixed = run_fix(&original, files).unwrap();

    assert!(fixed.contains("good"));
    assert!(!fixed.contains("missing"));
}

#[test]
fn duplicate_href_is_removed() {
    let original = opf(&[
        item("first", "image.png", "image/png"),
        item("second", "image.png", "image/png"),
    ]);

    let files = &[
        ("EPUB/image.png", PNG),
    ];

    let fixed = run_fix(&original, files).unwrap();

    assert!(fixed.contains(r#"id="first""#));
    assert!(!fixed.contains(r#"id="second""#));
}

// ------------------------------------------------------------
// Media type validation and repair
// ------------------------------------------------------------

#[test]
fn incorrect_media_type_is_fixed() {
    let original = opf(&[
        item("image", "image.png", "image/jpeg"),
    ]);

    let files = &[
        ("EPUB/image.png", PNG),
    ];

    let fixed = run_fix(&original, files).unwrap();

    let root = parse(&fixed);
    let manifest = root.get_child("manifest").unwrap();
    let item = manifest.get_child("item").unwrap();

    assert_eq!(
        item.attributes.get("media-type").unwrap(),
        "image/png"
    );
}

#[test]
fn missing_media_type_is_fixed() {
    let original = opf(&[
        r#"<item id="image" href="image.png"/>"#.to_string(),
    ]);

    let files = &[
        ("EPUB/image.png", PNG),
    ];

    let fixed = run_fix(&original, files).unwrap();

    let root = parse(&fixed);
    let manifest = root.get_child("manifest").unwrap();
    let item = manifest.get_child("item").unwrap();

    assert_eq!(
        item.attributes.get("media-type").unwrap(),
        "image/png"
    );
}

#[test]
fn unsupported_media_type_is_removed() {
    let original = opf(&[
        item("good", "image.png", "image/png"),
        item("bad", "script.js", "application/javascript"),
    ]);

    let files = &[
        ("EPUB/image.png", PNG),
        ("EPUB/script.js", UNKNOWN),
    ];

    let fixed = run_fix(&original, files).unwrap();

    assert!(fixed.contains("good"));
    assert!(!fixed.contains("bad"));
}

// ------------------------------------------------------------
// Combined pipeline
// ------------------------------------------------------------

#[test]
fn repairs_href_and_media_type_in_same_manifest() {
    let original = opf(&[
        item("good", "good.png", "image/png"),
        item("wrong_type", "wrong.png", "image/jpeg"),
        item("missing_file", "missing.png", "image/png"),
        item("duplicate", "good.png", "image/png"),
        r#"<item id="missing_href" media-type="image/png"/>"#.to_string(),
        item("unsupported", "script.js", "application/javascript"),
        item("good_gif", "animation.gif", "image/gif"),
    ]);

    let files = &[
        ("EPUB/good.png", PNG),
        ("EPUB/wrong.png", PNG),
        ("EPUB/animation.gif", GIF),
        ("EPUB/script.js", UNKNOWN),
    ];

    let fixed = run_fix(&original, files).unwrap();

    // Valid items remain.
    assert!(fixed.contains(r#"id="good""#));
    assert!(fixed.contains(r#"id="wrong_type""#));
    assert!(fixed.contains(r#"id="good_gif""#));

    // Invalid items are removed.
    assert!(!fixed.contains("missing_file"));
    assert!(!fixed.contains("duplicate"));
    assert!(!fixed.contains("missing_href"));
    assert!(!fixed.contains("unsupported"));

    // Incorrect media type is corrected.
    let root = parse(&fixed);
    let manifest = root.get_child("manifest").unwrap();

    let wrong = manifest.children.iter().find_map(|node| {
        let xmltree::XMLNode::Element(elem) = node else {
            return None;
        };

        (elem.attributes.get("id")? == "wrong_type")
            .then_some(elem)
    }).unwrap();

    assert_eq!(
        wrong.attributes.get("media-type").unwrap(),
        "image/png"
    );
}

// ------------------------------------------------------------
// Idempotency
// ------------------------------------------------------------

#[test]
fn fix_manifest_is_idempotent() {
    let original = opf(&[
        item("good", "good.png", "image/png"),
        item("wrong_type", "wrong.png", "image/jpeg"),
        item("missing_file", "missing.png", "image/png"),
        item("duplicate", "good.png", "image/png"),
        r#"<item id="missing_href" media-type="image/png"/>"#.to_string(),
    ]);

    let files = &[
        ("EPUB/good.png", PNG),
        ("EPUB/wrong.png", PNG),
    ];

    let first = run_fix(&original, files).unwrap();
    let second = run_fix(&first, files).unwrap();

    assert_same_xml(&first, &second);
}

#[test]
fn fix_manifest_preserves_valid_items_after_multiple_removals() {
    let original = opf(&[
        item("bad1", "missing1.png", "image/png"),
        item("good1", "good1.png", "image/png"),
        item("bad2", "missing2.png", "image/png"),
        item("good2", "good2.png", "image/png"),
        item("bad3", "missing3.png", "image/png"),
        item("good3", "good3.png", "image/png"),
    ]);

    let files = &[
        ("EPUB/good1.png", PNG),
        ("EPUB/good2.png", PNG),
        ("EPUB/good3.png", PNG),
    ];

    let fixed = run_fix(&original, files).unwrap();

    assert!(fixed.contains("good1"));
    assert!(fixed.contains("good2"));
    assert!(fixed.contains("good3"));

    assert!(!fixed.contains("bad1"));
    assert!(!fixed.contains("bad2"));
    assert!(!fixed.contains("bad3"));
}

// ------------------------------------------------------------
// Error handling
// ------------------------------------------------------------

#[test]
fn invalid_xml_returns_error() {
    let result = run_fix(
        "<package><manifest>",
        &[],
    );

    assert!(result.is_err());
}

#[test]
fn missing_manifest_returns_error() {
    let result = run_fix(
        r#"<package xmlns="http://www.idpf.org/2007/opf"/>"#,
        &[],
    );

    assert!(result.is_err());
}
