
use super::*;
use std::fs::File;
use std::io::Write;
use std::path::Path;
use tempfile::TempDir;
use zip::{write::SimpleFileOptions, ZipWriter};

const OPF_PATH: &str = "EPUB/";

fn create_epub(
    files: &[(&str, &[u8])],
) -> Result<(TempDir, ZipArchive<File>), Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("test.epub");

    let file = File::create(&path)?;
    let mut zip = ZipWriter::new(file);

    for (name, content) in files {
        zip.start_file(*name, SimpleFileOptions::default())?;
        zip.write_all(content)?;
    }

    zip.finish()?;

    let archive = ZipArchive::new(File::open(&path)?)?;

    Ok((dir, archive))
}

fn validate(
    opf: &str,
    files: &[(&str, &[u8])],
) -> Result<Vec<(usize, MediaError)>, Box<dyn Error>> {
    let (_dir, mut zip) = create_epub(files)?;

    validate_allowed_media_type(opf, OPF_PATH, &mut zip)
}

fn has_issue(
    issues: &[(usize, MediaError)],
    index: usize,
) -> bool {
    issues.iter().any(|(i, _)| *i == index)
}

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\
    \x00\x00\x00\x0DIHDR\
    \x00\x00\x00\x01\x00\x00\x00\x01\
    \x08\x06\x00\x00\x00";

const JPEG: &[u8] = b"\xff\xd8\xff\xe0";

const GIF: &[u8] = b"GIF89a";

const UNKNOWN: &[u8] = b"some unknown file format";

fn opf_item(href: &str, media_type: &str) -> String {
    format!(
        r#"<item id="test" href="{href}" media-type="{media_type}"/>"#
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

// ------------------------------------------------------------
// Validation tests
// ------------------------------------------------------------

#[test]
fn valid_png_has_no_issues() {
    let xml = opf(&[
        opf_item("image.png", "image/png"),
    ]);

    let issues = validate(
        &xml,
        &[("EPUB/image.png", PNG)],
    )
    .unwrap();

    assert!(issues.is_empty());
}

#[test]
fn valid_jpeg_has_no_issues() {
    let xml = opf(&[
        opf_item("image.jpg", "image/jpeg"),
    ]);

    let issues = validate(
        &xml,
        &[("EPUB/image.jpg", JPEG)],
    )
    .unwrap();

    assert!(issues.is_empty());
}

#[test]
fn valid_gif_has_no_issues() {
    let xml = opf(&[
        opf_item("image.gif", "image/gif"),
    ]);

    let issues = validate(
        &xml,
        &[("EPUB/image.gif", GIF)],
    )
    .unwrap();

    assert!(issues.is_empty());
}

#[test]
fn incorrect_declared_media_type_is_detected() {
    let xml = opf(&[
        opf_item("image.png", "image/jpeg"),
    ]);

    let issues = validate(
        &xml,
        &[("EPUB/image.png", PNG)],
    )
    .unwrap();

    assert_eq!(issues.len(), 1);
    assert!(matches!(
        &issues[0],
        (0, MediaError::FalseExt { old_ext, new_ext })
            if old_ext == "image/jpeg" && new_ext == "image/png"
    ));
}

#[test]
fn unsupported_media_type_is_detected() {
    let xml = opf(&[
        opf_item("script.js", "application/javascript"),
    ]);

    let issues = validate(
        &xml,
        &[("EPUB/script.js", UNKNOWN)],
    )
    .unwrap();

    assert_eq!(issues.len(), 1);
    assert!(matches!(
        &issues[0],
        (0, MediaError::NoExtensionFound)
    ));
}

#[test]
fn unknown_file_type_is_detected() {
    let xml = opf(&[
        opf_item("unknown", "application/octet-stream"),
    ]);

    let issues = validate(
        &xml,
        &[("EPUB/unknown", UNKNOWN)],
    )
    .unwrap();

    assert_eq!(issues.len(), 1);
    assert!(matches!(
        &issues[0],
        (0, MediaError::NoExtensionFound)
    ));
}

#[test]
fn valid_items_are_not_flagged_alongside_invalid_items() {
    let xml = opf(&[
        opf_item("good.png", "image/png"),
        opf_item("bad.png", "image/jpeg"),
        opf_item("good.gif", "image/gif"),
    ]);

    let issues = validate(
        &xml,
        &[
            ("EPUB/good.png", PNG),
            ("EPUB/bad.png", PNG),
            ("EPUB/good.gif", GIF),
        ],
    )
    .unwrap();

    assert_eq!(issues.len(), 1);
    assert!(has_issue(&issues, 1));
    assert!(!has_issue(&issues, 0));
    assert!(!has_issue(&issues, 2));
}

// ------------------------------------------------------------
// Repair tests
// ------------------------------------------------------------

#[test]
fn fix_element_types_corrects_media_type() {
    let xml = opf(&[
        opf_item("image.png", "image/jpeg"),
    ]);

    let issues = validate(
        &xml,
        &[("EPUB/image.png", PNG)],
    )
    .unwrap();

    let fixed = fix_element_types(&xml, issues).unwrap();

    assert!(fixed.contains(r#"media-type="image/png""#));
}

#[test]
fn fix_element_types_drops_unknown_files() {
    let xml = opf(&[
        opf_item("unknown", "application/octet-stream"),
    ]);

    let issues = validate(
        &xml,
        &[("EPUB/unknown", UNKNOWN)],
    )
    .unwrap();

    let fixed = fix_element_types(&xml, issues).unwrap();

    assert!(!fixed.contains("unknown"));
}

#[test]
fn fix_element_types_drops_unsupported_files() {
    let xml = opf(&[
        opf_item("script.js", "application/javascript"),
    ]);

    let issues = validate(
        &xml,
        &[("EPUB/script.js", UNKNOWN)],
    )
    .unwrap();

    let fixed = fix_element_types(&xml, issues).unwrap();

    assert!(!fixed.contains("script.js"));
}

// ------------------------------------------------------------
// Full validation -> repair -> validation pipeline
// ------------------------------------------------------------

#[test]
fn repair_pipeline_produces_valid_opf() {
    let original = opf(&[
        opf_item("good.png", "image/png"),
        opf_item("wrong.png", "image/jpeg"),
        opf_item("unknown", "application/octet-stream"),
        opf_item("script.js", "application/javascript"),
        opf_item("good.gif", "image/gif"),
    ]);

    let files = &[
        ("EPUB/good.png", PNG),
        ("EPUB/wrong.png", PNG),
        ("EPUB/unknown", UNKNOWN),
        ("EPUB/script.js", UNKNOWN),
        ("EPUB/good.gif", GIF),
    ];

    // First validation.
    let issues = validate(&original, files).unwrap();

    assert_eq!(issues.len(), 3);
    assert!(matches!(&issues[0], (1, MediaError::FalseExt { .. })));
    assert!(matches!(&issues[1], (2, MediaError::NoExtensionFound)));
    assert!(matches!(&issues[2], (3, MediaError::NoExtensionFound)));

    // Repair.
    let fixed = fix_element_types(&original, issues).unwrap();

    // Verify repaired XML is parseable.
    Element::parse(fixed.as_bytes()).unwrap();

    // Second validation.
    let remaining = validate(&fixed, files).unwrap();

    assert!(
        remaining.is_empty(),
        "Validation still has errors after repair: {}",
        remaining.len()
    );
}

#[test]
fn repair_pipeline_is_idempotent() {
    let original = opf(&[
        opf_item("wrong.png", "image/jpeg"),
    ]);

    let files = &[("EPUB/wrong.png", PNG)];

    let first_issues = validate(&original, files).unwrap();
    let first_fixed = fix_element_types(&original, first_issues).unwrap();

    let second_issues = validate(&first_fixed, files).unwrap();

    assert!(second_issues.is_empty());

    // Running repair again must not change anything.
    let second_fixed =
        fix_element_types(&first_fixed, second_issues).unwrap();

    let first_root = Element::parse(first_fixed.as_bytes()).unwrap();
    let second_root = Element::parse(second_fixed.as_bytes()).unwrap();

    assert_eq!(first_root, second_root);
}

// ------------------------------------------------------------
// Index handling
// ------------------------------------------------------------

#[test]
fn removing_multiple_items_does_not_shift_indices() {
    let original = opf(&[
        opf_item("unknown1", "application/octet-stream"),
        opf_item("good.png", "image/png"),
        opf_item("unknown2", "application/octet-stream"),
        opf_item("good.gif", "image/gif"),
    ]);

    let files = &[
        ("EPUB/unknown1", UNKNOWN),
        ("EPUB/good.png", PNG),
        ("EPUB/unknown2", UNKNOWN),
        ("EPUB/good.gif", GIF),
    ];

    let issues = validate(&original, files).unwrap();

    assert_eq!(issues.len(), 2);

    let fixed = fix_element_types(&original, issues).unwrap();

    assert!(fixed.contains("good.png"));
    assert!(fixed.contains("good.gif"));
    assert!(!fixed.contains("unknown1"));
    assert!(!fixed.contains("unknown2"));

    assert!(validate(&fixed, files).unwrap().is_empty());
}
