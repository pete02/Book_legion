use std::{
    fs::File,
    io::{Cursor, Read, Seek, SeekFrom, Write},
};

use image::{DynamicImage, ImageFormat, RgbImage};
use xmltree::{Element, XMLNode};
use zip::{write::SimpleFileOptions, ZipArchive, ZipWriter};

use crate::cover::validate_cover;

// ---------- fixtures ----------

fn encode(format: ImageFormat, width: u32, height: u32) -> Vec<u8> {
    let mut out = Cursor::new(Vec::new());
    DynamicImage::ImageRgb8(RgbImage::new(width, height))
        .write_to(&mut out, format)
        .unwrap();
    out.into_inner()
}

fn png(width: u32, height: u32) -> Vec<u8> {
    encode(ImageFormat::Png, width, height)
}

fn jpeg(width: u32, height: u32) -> Vec<u8> {
    encode(ImageFormat::Jpeg, width, height)
}

fn gif(width: u32, height: u32) -> Vec<u8> {
    encode(ImageFormat::Gif, width, height)
}

fn page_with_image(src: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<html xmlns="http://www.w3.org/1999/xhtml">
<head><title>Page</title></head>
<body><img src="{src}" alt="cover"/></body>
</html>"#
    )
}

fn opf(metadata: &str, items: &str, spine: &str, guide: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<package xmlns="http://www.idpf.org/2007/opf"
    xmlns:dc="http://purl.org/dc/elements/1.1/"
    version="3.0" unique-identifier="book-id">
    <metadata>
        <dc:identifier id="book-id">test-book</dc:identifier>
        <dc:title>Test Book</dc:title>
        <dc:language>en</dc:language>
        {metadata}
    </metadata>
    <manifest>{items}</manifest>
    <spine>{spine}</spine>
    <guide>{guide}</guide>
</package>"#
    )
}

fn item(id: &str, href: &str, media_type: &str, properties: &str) -> String {
    let properties = if properties.is_empty() {
        String::new()
    } else {
        format!(r#" properties="{properties}""#)
    };
    format!(r#"<item id="{id}" href="{href}" media-type="{media_type}"{properties}/>"#)
}

fn make_zip(entries: &[(&str, &[u8])]) -> ZipArchive<File> {
    let mut writer = ZipWriter::new(tempfile::tempfile().unwrap());
    for (name, content) in entries {
        writer.start_file(*name, SimpleFileOptions::default()).unwrap();
        writer.write_all(content).unwrap();
    }
    let mut file = writer.finish().unwrap();
    file.seek(SeekFrom::Start(0)).unwrap();
    ZipArchive::new(file).unwrap()
}

fn finish(writer: ZipWriter<File>) -> ZipArchive<File> {
    let mut file = writer.finish().unwrap();
    file.seek(SeekFrom::Start(0)).unwrap();
    ZipArchive::new(file).unwrap()
}

fn read_bytes(archive: &mut ZipArchive<File>, name: &str) -> Vec<u8> {
    let mut bytes = Vec::new();
    archive
        .by_name(name)
        .unwrap_or_else(|_| panic!("{name} not in output archive"))
        .read_to_end(&mut bytes)
        .unwrap();
    bytes
}

fn names(archive: &ZipArchive<File>) -> Vec<String> {
    archive.file_names().map(String::from).collect()
}

type RunResult = (Result<String, Box<dyn std::error::Error>>, ZipArchive<File>);

fn run(opf: &str, entries: &[(&str, &[u8])]) -> RunResult {
    let mut input = make_zip(entries);
    let mut output = ZipWriter::new(tempfile::tempfile().unwrap());
    let result = validate_cover(opf, &mut input, &mut output);
    (result, finish(output))
}

#[derive(Debug)]
struct Item {
    id: String,
    href: String,
    media_type: String,
    properties: Vec<String>,
}

fn attr(element: &Element, name: &str) -> String {
    element.attributes.get(name).cloned().unwrap_or_default()
}

fn manifest(opf: &str) -> Vec<Item> {
    let package = Element::parse(opf.as_bytes()).expect("returned OPF is not well-formed");
    let manifest = package.get_child("manifest").unwrap();
    manifest
        .children
        .iter()
        .filter_map(XMLNode::as_element)
        .map(|element| Item {
            id: attr(element, "id"),
            href: attr(element, "href"),
            media_type: attr(element, "media-type"),
            properties: attr(element, "properties")
                .split_whitespace()
                .map(String::from)
                .collect(),
        })
        .collect()
}

fn cover_item(opf: &str) -> Item {
    manifest(opf)
        .into_iter()
        .find(|item| item.id == "cover")
        .expect("no item with id=\"cover\"")
}

fn spine_idrefs(opf: &str) -> Vec<String> {
    let package = Element::parse(opf.as_bytes()).unwrap();
    package
        .get_child("spine")
        .unwrap()
        .children
        .iter()
        .filter_map(XMLNode::as_element)
        .map(|itemref| attr(itemref, "idref"))
        .collect()
}

fn has_cover_meta(opf: &str) -> bool {
    let package = Element::parse(opf.as_bytes()).unwrap();
    package
        .get_child("metadata")
        .unwrap()
        .children
        .iter()
        .filter_map(XMLNode::as_element)
        .any(|meta| meta.name == "meta" && attr(meta, "name") == "cover")
}

fn dimensions(bytes: &[u8]) -> (u32, u32) {
    let image = image::load_from_memory(bytes).expect("output cover is not decodable");
    (image.width(), image.height())
}

fn assert_in_range(bytes: &[u8]) {
    let (width, height) = dimensions(bytes);
    assert!((100..=10_000).contains(&width), "width {width}");
    assert!((100..=10_000).contains(&height), "height {height}");
}

fn assert_unique_ids(opf: &str) {
    let mut ids: Vec<String> = manifest(opf).into_iter().map(|item| item.id).collect();
    ids.sort();
    let before = ids.len();
    ids.dedup();
    assert_eq!(before, ids.len(), "duplicate manifest ids in {opf}");
}

// ---------- cover that is already fine ----------

mod valid_cover {
    use super::*;

    #[test]
    fn is_written_byte_for_byte() {
        let image = png(600, 800);
        let opf = opf("", &item("cover", "cover.png", "image/png", "cover-image"), "", "");
        let (result, mut out) = run(&opf, &[("cover.png", image.as_slice())]);

        assert!(result.is_ok(), "{:?}", result.err());
        assert_eq!(read_bytes(&mut out, "cover.png"), image);
    }

    #[test]
    fn missing_cover_image_property_is_added() {
        let image = png(600, 800);
        let opf = opf("", &item("cover", "cover.png", "image/png", ""), "", "");
        let (result, _) = run(&opf, &[("cover.png", image.as_slice())]);

        let cover = cover_item(&result.unwrap());
        assert!(cover.properties.contains(&"cover-image".to_string()));
    }

    #[test]
    fn media_type_is_taken_from_the_file_contents() {
        let image = jpeg(600, 800);
        let opf = opf("", &item("cover", "cover.jpg", "image/jpg", "cover-image"), "", "");
        let (result, _) = run(&opf, &[("cover.jpg", image.as_slice())]);

        let cover = cover_item(&result.unwrap());
        assert_eq!(cover.media_type, "image/jpeg");
        assert_eq!(cover.href, "cover.jpg");
    }
}

// ---------- finding the real cover ----------

mod locating_the_cover {
    use super::*;

    #[test]
    fn by_cover_image_property() {
        let image = png(600, 800);
        let opf = opf("", &item("img", "images/front.png", "image/png", "cover-image"), "", "");
        let (result, _) = run(&opf, &[("images/front.png", image.as_slice())]);

        let cover = cover_item(&result.unwrap());
        assert_eq!(cover.href, "images/front.png");
    }

    #[test]
    fn by_cover_meta() {
        let image = png(600, 800);
        let opf = opf(
            r#"<meta name="cover" content="pic"/>"#,
            &item("pic", "front.png", "image/png", ""),
            "",
            "",
        );
        let (result, _) = run(&opf, &[("front.png", image.as_slice())]);

        assert_eq!(cover_item(&result.unwrap()).href, "front.png");
    }

    #[test]
    fn by_guide_reference_to_an_image() {
        let image = png(600, 800);
        let opf = opf(
            "",
            &item("pic", "front.png", "image/png", ""),
            "",
            r#"<reference type="cover" title="Cover" href="front.png"/>"#,
        );
        let (result, _) = run(&opf, &[("front.png", image.as_slice())]);

        assert_eq!(cover_item(&result.unwrap()).href, "front.png");
    }

    #[test]
    fn by_guide_reference_through_an_xhtml_wrapper_in_a_subdirectory() {
        let image = png(600, 800);
        let wrapper = page_with_image("../Images/front.png");
        let items = format!(
            "{}{}",
            item("wrapper", "Text/cover.xhtml", "application/xhtml+xml", ""),
            item("pic", "Images/front.png", "image/png", "")
        );
        let opf = opf(
            "",
            &items,
            "",
            r#"<reference type="cover" href="Text/cover.xhtml"/>"#,
        );
        let (result, _) = run(
            &opf,
            &[
                ("Text/cover.xhtml", wrapper.as_bytes()),
                ("Images/front.png", image.as_slice()),
            ],
        );

        assert_eq!(cover_item(&result.unwrap()).href, "Images/front.png");
    }

    #[test]
    fn by_first_image_in_first_spine_item() {
        let image = png(600, 800);
        let page = page_with_image("pic.png");
        let items = format!(
            "{}{}",
            item("chapter0", "chapter_0.xhtml", "application/xhtml+xml", ""),
            item("pic", "pic.png", "image/png", "")
        );
        let opf = opf("", &items, r#"<itemref idref="chapter0"/>"#, "");
        let (result, _) = run(
            &opf,
            &[("chapter_0.xhtml", page.as_bytes()), ("pic.png", image.as_slice())],
        );

        assert_eq!(cover_item(&result.unwrap()).href, "pic.png");
    }

    #[test]
    fn cover_image_property_beats_cover_meta() {
        let (a, b) = (png(200, 300), png(300, 400));
        let items = format!(
            "{}{}",
            item("a", "a.png", "image/png", "cover-image"),
            item("b", "b.png", "image/png", "")
        );
        let opf = opf(r#"<meta name="cover" content="b"/>"#, &items, "", "");
        let (result, out) = run(&opf, &[("a.png", a.as_slice()), ("b.png", b.as_slice())]);

        assert_eq!(cover_item(&result.unwrap()).href, "a.png");
        assert_eq!(names(&out), vec!["a.png".to_string()]);
    }

    #[test]
    fn cover_meta_beats_guide_reference() {
        let (a, b) = (png(200, 300), png(300, 400));
        let items = format!(
            "{}{}",
            item("a", "a.png", "image/png", ""),
            item("b", "b.png", "image/png", "")
        );
        let opf = opf(
            r#"<meta name="cover" content="b"/>"#,
            &items,
            "",
            r#"<reference type="cover" href="a.png"/>"#,
        );
        let (result, _) = run(&opf, &[("a.png", a.as_slice()), ("b.png", b.as_slice())]);

        assert_eq!(cover_item(&result.unwrap()).href, "b.png");
    }
}

// ---------- removing other claims to being the cover ----------

mod cleaning_up_other_markers {
    use super::*;

    #[test]
    fn other_cover_image_properties_are_removed() {
        let (a, b) = (png(200, 300), png(300, 400));
        let items = format!(
            "{}{}",
            item("a", "a.png", "image/png", "cover-image"),
            item("b", "b.png", "image/png", "cover-image")
        );
        let (result, _) = run(&opf("", &items, "", ""), &[("a.png", a.as_slice()), ("b.png", b.as_slice())]);

        let fixed = result.unwrap();
        let with_property: Vec<_> = manifest(&fixed)
            .into_iter()
            .filter(|item| item.properties.contains(&"cover-image".to_string()))
            .collect();
        assert_eq!(with_property.len(), 1, "{with_property:?}");
        assert_eq!(with_property[0].id, "cover");
        assert_eq!(manifest(&fixed).len(), 2, "no item should be dropped");
    }

    #[test]
    fn cover_meta_is_removed() {
        let image = png(600, 800);
        let opf = opf(
            r#"<meta name="cover" content="pic"/>"#,
            &item("pic", "front.png", "image/png", ""),
            "",
            "",
        );
        let (result, _) = run(&opf, &[("front.png", image.as_slice())]);

        assert!(!has_cover_meta(&result.unwrap()));
    }

    #[test]
    fn unrelated_properties_on_the_cover_item_are_kept() {
        let image = png(600, 800);
        let opf = opf("", &item("img", "front.png", "image/png", "foo cover-image"), "", "");
        let (result, _) = run(&opf, &[("front.png", image.as_slice())]);

        let cover = cover_item(&result.unwrap());
        assert!(cover.properties.contains(&"foo".to_string()));
        assert!(cover.properties.contains(&"cover-image".to_string()));
    }

    #[test]
    fn item_holding_the_cover_id_is_renamed_and_spine_follows() {
        let image = png(600, 800);
        let wrapper = page_with_image("pic.png");
        let items = format!(
            "{}{}",
            item("cover", "cover.xhtml", "application/xhtml+xml", ""),
            item("img", "pic.png", "image/png", "cover-image")
        );
        let opf = opf("", &items, r#"<itemref idref="cover"/>"#, "");
        let (result, _) = run(
            &opf,
            &[("cover.xhtml", wrapper.as_bytes()), ("pic.png", image.as_slice())],
        );

        let fixed = result.unwrap();
        assert_eq!(cover_item(&fixed).href, "pic.png");
        assert_unique_ids(&fixed);

        let wrapper_item = manifest(&fixed)
            .into_iter()
            .find(|item| item.href == "cover.xhtml")
            .unwrap();
        assert_ne!(wrapper_item.id, "cover");
        assert_eq!(spine_idrefs(&fixed), vec![wrapper_item.id]);
    }
}

// ---------- images that cannot be used as they are ----------

mod unusable_images {
    use super::*;

    #[test]
    fn oversized_side_is_scaled_into_range() {
        let image = png(10_001, 100);
        let opf = opf("", &item("cover", "cover.png", "image/png", "cover-image"), "", "");
        let (result, mut out) = run(&opf, &[("cover.png", image.as_slice())]);

        assert!(result.is_ok(), "{:?}", result.err());
        assert_in_range(&read_bytes(&mut out, "cover.png"));
    }

    #[test]
    fn undersized_cover_is_scaled_up() {
        let image = png(50, 80);
        let opf = opf("", &item("cover", "cover.png", "image/png", "cover-image"), "", "");
        let (result, mut out) = run(&opf, &[("cover.png", image.as_slice())]);

        assert!(result.is_ok(), "{:?}", result.err());
        assert_in_range(&read_bytes(&mut out, "cover.png"));
    }

    #[test]
    fn impossible_aspect_ratio_is_replaced_by_a_placeholder() {
        let image = png(20_000, 10);
        let opf = opf("", &item("img", "front.png", "image/png", "cover-image"), "", "");
        let (result, mut out) = run(&opf, &[("front.png", image.as_slice())]);

        let cover = cover_item(&result.unwrap());
        assert_eq!(cover.href, "cover.png");
        assert_in_range(&read_bytes(&mut out, "cover.png"));
    }

    #[test]
    fn undecodable_data_is_replaced_by_a_placeholder() {
        let opf = opf("", &item("cover", "cover.png", "image/png", "cover-image"), "", "");
        let (result, mut out) = run(&opf, &[("cover.png", b"not an image".as_slice())]);

        assert!(result.is_ok(), "{:?}", result.err());
        assert_in_range(&read_bytes(&mut out, "cover.png"));
    }

    #[test]
    fn cover_missing_from_the_archive_is_replaced_by_a_placeholder() {
        let opf = opf("", &item("cover", "cover.png", "image/png", "cover-image"), "", "");
        let (result, mut out) = run(&opf, &[]);

        assert!(result.is_ok(), "{:?}", result.err());
        assert_in_range(&read_bytes(&mut out, "cover.png"));
    }
}

// ---------- no cover at all ----------

mod placeholder_cover {
    use super::*;

    fn bookless_opf() -> String {
        opf("", "", "", "")
    }

    #[test]
    fn book_without_images_gets_a_placeholder_item() {
        let (result, mut out) = run(&bookless_opf(), &[]);

        let cover = cover_item(&result.unwrap());
        assert_eq!(cover.href, "cover.png");
        assert_eq!(cover.media_type, "image/png");
        assert!(cover.properties.contains(&"cover-image".to_string()));
        assert_in_range(&read_bytes(&mut out, "cover.png"));
    }

    #[test]
    fn different_titles_give_different_placeholders() {
        let (_, mut first) = run(&bookless_opf().replace("Test Book", "First Title"), &[]);
        let (_, mut second) = run(&bookless_opf().replace("Test Book", "Second Title"), &[]);

        assert_ne!(read_bytes(&mut first, "cover.png"), read_bytes(&mut second, "cover.png"));
    }

    #[test]
    fn very_long_title_still_renders() {
        let title = "word ".repeat(300);
        let (result, mut out) = run(&bookless_opf().replace("Test Book", &title), &[]);

        assert!(result.is_ok(), "{:?}", result.err());
        assert_in_range(&read_bytes(&mut out, "cover.png"));
    }

    #[test]
    fn non_ascii_title_still_renders() {
        let (result, mut out) = run(&bookless_opf().replace("Test Book", "Ääkköset 日本語"), &[]);

        assert!(result.is_ok(), "{:?}", result.err());
        assert_in_range(&read_bytes(&mut out, "cover.png"));
    }
}

// ---------- what the function leaves behind ----------

mod output {
    use super::*;

    #[test]
    fn only_the_cover_is_written_to_the_archive() {
        let image = png(600, 800);
        let page = page_with_image("front.png");
        let items = format!(
            "{}{}",
            item("chapter0", "chapter_0.xhtml", "application/xhtml+xml", ""),
            item("cover", "front.png", "image/png", "cover-image")
        );
        let (_, out) = run(
            &opf("", &items, "", ""),
            &[("chapter_0.xhtml", page.as_bytes()), ("front.png", image.as_slice())],
        );

        assert_eq!(names(&out), vec!["front.png".to_string()]);
    }

    #[test]
    fn unrelated_manifest_items_are_kept() {
        let image = png(600, 800);
        let items = format!(
            "{}{}",
            item("chapter0", "chapter_0.xhtml", "application/xhtml+xml", ""),
            item("cover", "front.png", "image/png", "cover-image")
        );
        let (result, _) = run(&opf("", &items, "", ""), &[("front.png", image.as_slice())]);

        let chapter = manifest(&result.unwrap())
            .into_iter()
            .find(|item| item.id == "chapter0")
            .expect("chapter item was lost");
        assert_eq!(chapter.href, "chapter_0.xhtml");
    }

    #[test]
    fn opf_without_a_manifest_is_an_error() {
        let opf = r#"<package xmlns="http://www.idpf.org/2007/opf"><metadata/></package>"#;
        let (result, out) = run(opf, &[]);

        assert!(result.is_err());
        assert!(names(&out).is_empty());
    }

    #[test]
    fn malformed_opf_is_an_error() {
        let (result, out) = run("<package><manifest></package>", &[]);

        assert!(result.is_err());
        assert!(names(&out).is_empty());
    }
}