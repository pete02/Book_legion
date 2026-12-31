use std::{
    fs::File,
    io::{Read, Seek, SeekFrom, Write},
};

use zip::{write::SimpleFileOptions, ZipArchive, ZipWriter};

use crate::verifier::nav::validate_nav;

// ---------- fixtures ----------

const CHAPTER: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<html xmlns="http://www.w3.org/1999/xhtml">
<head><title>Chapter</title></head>
<body><h1>Chapter One</h1><p>Some text.</p></body>
</html>"#;

const NAV_ITEM: &str =
    r#"<item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/>"#;
const CHAPTER_ITEM: &str =
    r#"<item id="chapter0" href="chapter_0.xhtml" media-type="application/xhtml+xml"/>"#;
const NCX_ITEM: &str =
    r#"<item id="ncx" href="toc.ncx" media-type="application/x-dtbncx+xml"/>"#;

fn nav_doc(body: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE html>
<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops">
<head><title>Table of Contents</title></head>
<body><nav epub:type="toc">{body}</nav></body>
</html>"#
    )
}

fn good_nav() -> String {
    nav_doc(r#"<ol><li><a href="chapter_0.xhtml">Intro</a></li></ol>"#)
}

const NCX_DOC: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<ncx xmlns="http://www.daisy.org/z3986/2005/ncx/" version="2005-1">
  <head/>
  <docTitle><text>Test Book</text></docTitle>
  <navMap>
    <navPoint id="p1" playOrder="1">
      <navLabel><text>From NCX</text></navLabel>
      <content src="chapter_0.xhtml"/>
    </navPoint>
  </navMap>
</ncx>"#;

fn opf(items: &str, spine: &str) -> String {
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
    <manifest>{items}</manifest>
    <spine>{spine}</spine>
</package>"#
    )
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

fn new_output() -> ZipWriter<File> {
    ZipWriter::new(tempfile::tempfile().unwrap())
}

fn finish(writer: ZipWriter<File>) -> ZipArchive<File> {
    let mut file = writer.finish().unwrap();
    file.seek(SeekFrom::Start(0)).unwrap();
    ZipArchive::new(file).unwrap()
}

fn read(archive: &mut ZipArchive<File>, name: &str) -> String {
    let mut text = String::new();
    archive
        .by_name(name)
        .unwrap_or_else(|_| panic!("{name} not in output archive"))
        .read_to_string(&mut text)
        .unwrap();
    text
}

fn names(archive: &ZipArchive<File>) -> Vec<String> {
    archive.file_names().map(String::from).collect()
}

/// Runs validate_nav and returns (result, output archive).
fn run(
    opf: &str,
    entries: &[(&str, &[u8])],
) -> (Result<(String,String), Box<dyn std::error::Error>>, ZipArchive<File>) {
    let mut input = make_zip(entries);
    let mut output = new_output();
    let result = validate_nav(opf, &mut input, &mut output);
    (result, finish(output))
}

// ---------- existing, correct nav ----------

mod correct_nav {
    use super::*;

    #[test]
    fn valid_nav_is_written_to_same_href() {
        let opf = opf(&format!("{NAV_ITEM}{CHAPTER_ITEM}"), "");
        let nav = good_nav();
        let (result, mut out) = run(
            &opf,
            &[("nav.xhtml", nav.as_bytes()), ("chapter_0.xhtml", CHAPTER.as_bytes())],
        );

        assert!(result.is_ok(), "{:?}", result.err());
        let written = read(&mut out, "nav.xhtml");
        assert!(written.contains(r#"epub:type="toc""#));
        assert!(written.contains("chapter_0.xhtml"));
        assert!(written.contains("Intro"));
    }

    #[test]
    fn opf_is_returned_unchanged() {
        let opf = opf(&format!("{NAV_ITEM}{CHAPTER_ITEM}"), "");
        let nav = good_nav();
        let (result, _) = run(
            &opf,
            &[("nav.xhtml", nav.as_bytes()), ("chapter_0.xhtml", CHAPTER.as_bytes())],
        );

        assert_eq!(result.unwrap().0, opf);
    }

    #[test]
    fn only_the_nav_is_written() {
        let opf = opf(&format!("{NAV_ITEM}{CHAPTER_ITEM}"), "");
        let nav = good_nav();
        let (_, out) = run(
            &opf,
            &[("nav.xhtml", nav.as_bytes()), ("chapter_0.xhtml", CHAPTER.as_bytes())],
        );

        assert_eq!(names(&out), vec!["nav.xhtml".to_string()]);
    }

    #[test]
    fn nav_in_subdirectory_is_written_to_that_path() {
        let items = r#"<item id="nav" href="Text/nav.xhtml" media-type="application/xhtml+xml" properties="nav"/>"#;
        let nav = nav_doc(r#"<ol><li><a href="chapter_0.xhtml">Intro</a></li></ol>"#);
        let (result, mut out) = run(
            &opf(items, ""),
            &[("Text/nav.xhtml", nav.as_bytes()), ("Text/chapter_0.xhtml", CHAPTER.as_bytes())],
        );

        assert!(result.is_ok(), "{:?}", result.err());
        assert!(read(&mut out, "Text/nav.xhtml").contains("Intro"));
    }
}

// ---------- nav present but not declared ----------

mod incorrect_nav {
    use super::*;

    #[test]
    fn nav_property_is_added_to_returned_opf() {
        let items = format!(
            r#"<item id="contents" href="contents.xhtml" media-type="application/xhtml+xml"/>{CHAPTER_ITEM}"#
        );
        let nav = good_nav();
        let (result, _) = run(
            &opf(&items, ""),
            &[("contents.xhtml", nav.as_bytes()), ("chapter_0.xhtml", CHAPTER.as_bytes())],
        );

        let fixed = result.expect("should succeed");
        assert!(fixed.0.contains(r#"properties="nav""#), "opf: {}",fixed.0);
    }

    #[test]
    fn nav_is_written_to_its_original_href() {
        let items = format!(
            r#"<item id="contents" href="contents.xhtml" media-type="application/xhtml+xml"/>{CHAPTER_ITEM}"#
        );
        let nav = good_nav();
        let (result, mut out) = run(
            &opf(&items, ""),
            &[("contents.xhtml", nav.as_bytes()), ("chapter_0.xhtml", CHAPTER.as_bytes())],
        );

        assert!(result.is_ok());
        assert!(read(&mut out, "contents.xhtml").contains(r#"epub:type="toc""#));
    }
}

// ---------- NCX fallback ----------

mod ncx {
    use super::*;

    #[test]
    fn ncx_is_converted_to_a_nav() {
        let opf = opf(&format!("{NCX_ITEM}{CHAPTER_ITEM}"), "");
        let (result, mut out) = run(
            &opf,
            &[("toc.ncx", NCX_DOC.as_bytes()), ("chapter_0.xhtml", CHAPTER.as_bytes())],
        );

        assert!(result.is_ok(), "{:?}", result.err());

        // Whatever path it was written to, the output must be a toc nav,
        // not raw NCX.
        let all = names(&out);
        assert_eq!(all.len(), 1, "files: {all:?}");
        let written = read(&mut out, &all[0]);
        assert!(written.contains(r#"epub:type="toc""#), "output: {written}");
        assert!(written.contains("From NCX"));
        assert!(written.contains("chapter_0.xhtml"));
        assert!(!written.contains("<ncx"));
    }

    #[test]
    fn broken_nav_falls_back_to_ncx() {
        let items = format!(
            r#"{NAV_ITEM}{NCX_ITEM}{CHAPTER_ITEM}"#
        );
        let (result, mut out) = run(
            &opf(&items, ""),
            &[
                ("nav.xhtml", b"not xml"),
                ("toc.ncx", NCX_DOC.as_bytes()),
                ("chapter_0.xhtml", CHAPTER.as_bytes()),
            ],
        );

        assert!(result.is_ok(), "{:?}", result.err());
        let all = names(&out);
        let written = read(&mut out, &all[0]);
        assert!(written.contains("From NCX"));
    }
}

// ---------- no nav at all: generate ----------

mod generated {
    use super::*;

    #[test]
    fn nav_is_generated_from_headings() {
        let opf = opf(CHAPTER_ITEM, r#"<itemref idref="chapter0"/>"#);
        let (result, mut out) = run(&opf, &[("chapter_0.xhtml", CHAPTER.as_bytes())]);

        assert!(result.is_ok(), "{:?}", result.err());
        let written = read(&mut out, "nav.xhtml");
        assert!(written.contains(r#"epub:type="toc""#));
        assert!(written.contains(r#"<a href="chapter_0.xhtml">Chapter One</a>"#));
    }

    #[test]
    fn untitled_chapters_are_numbered() {
        let chapter = b"<html><body><span>no heading</span></body></html>";
        let opf = opf(CHAPTER_ITEM, r#"<itemref idref="chapter0"/>"#);
        let (result, mut out) = run(&opf, &[("chapter_0.xhtml", chapter)]);

        assert!(result.is_ok(), "{:?}", result.err());
        assert!(read(&mut out, "nav.xhtml")
            .contains(r#"<a href="chapter_0.xhtml">1</a>"#));
    }

    #[test]
    fn book_with_no_chapters_is_an_error() {
        let (result, out) = run(&opf("", ""), &[]);

        assert!(result.is_err());
        assert!(names(&out).is_empty());
    }
}

// ---------- verification / repair ----------

mod verification {
    use super::*;

    #[test]
    fn blank_link_labels_get_generic_names() {
        let opf = opf(&format!("{NAV_ITEM}{CHAPTER_ITEM}"), "");
        let nav = nav_doc(r#"<ol><li><a href="chapter_0.xhtml">   </a></li></ol>"#);
        let (result, mut out) = run(
            &opf,
            &[("nav.xhtml", nav.as_bytes()), ("chapter_0.xhtml", CHAPTER.as_bytes())],
        );

        assert!(result.is_ok(), "{:?}", result.err());
        assert!(read(&mut out, "nav.xhtml").contains("Chapter 1"));
    }

    #[test]
    fn multiple_lists_are_merged() {
        let items = format!(
            r#"{NAV_ITEM}{CHAPTER_ITEM}<item id="c1" href="chapter_1.xhtml" media-type="application/xhtml+xml"/>"#
        );
        let nav = nav_doc(
            r#"<ol><li><a href="chapter_0.xhtml">A</a></li></ol>
               <ol><li><a href="chapter_1.xhtml">B</a></li></ol>"#,
        );
        let (result, mut out) = run(
            &opf(&items, ""),
            &[
                ("nav.xhtml", nav.as_bytes()),
                ("chapter_0.xhtml", CHAPTER.as_bytes()),
                ("chapter_1.xhtml", CHAPTER.as_bytes()),
            ],
        );

        assert!(result.is_ok(), "{:?}", result.err());
        let written = read(&mut out, "nav.xhtml");
        assert_eq!(written.matches("<ol").count(), 1, "output: {written}");
        assert!(written.contains("chapter_0.xhtml") && written.contains("chapter_1.xhtml"));
    }

    #[test]
    fn nested_lists_are_flattened() {
        let items = format!(
            r#"{NAV_ITEM}{CHAPTER_ITEM}<item id="c1" href="chapter_1.xhtml" media-type="application/xhtml+xml"/>"#
        );
        let nav = nav_doc(
            r#"<ol><li><a href="chapter_0.xhtml">A</a>
                 <ol><li><a href="chapter_1.xhtml">B</a></li></ol>
               </li></ol>"#,
        );
        let (result, mut out) = run(
            &opf(&items, ""),
            &[
                ("nav.xhtml", nav.as_bytes()),
                ("chapter_0.xhtml", CHAPTER.as_bytes()),
                ("chapter_1.xhtml", CHAPTER.as_bytes()),
            ],
        );

        assert!(result.is_ok(), "{:?}", result.err());
        let written = read(&mut out, "nav.xhtml");
        assert_eq!(written.matches("<ol").count(), 1, "output: {written}");
    }

    #[test]
    fn links_to_missing_files_are_an_error() {
        let opf = opf(NAV_ITEM, "");
        let nav = nav_doc(r#"<ol><li><a href="gone.xhtml">Gone</a></li></ol>"#);
        let (result, out) = run(&opf, &[("nav.xhtml", nav.as_bytes())]);

        assert!(result.is_err());
        assert!(names(&out).is_empty(), "nothing should be written on failure");
    }

    #[test]
    fn nav_with_no_list_is_an_error() {
        let opf = opf(NAV_ITEM, "");
        let nav = nav_doc("");
        let (result, out) = run(&opf, &[("nav.xhtml", nav.as_bytes())]);

        assert!(result.is_err());
        assert!(names(&out).is_empty());
    }

    #[test]
    fn nav_with_empty_list_is_an_error() {
        let opf = opf(NAV_ITEM, "");
        let nav = nav_doc("<ol></ol>");
        let (result, out) = run(&opf, &[("nav.xhtml", nav.as_bytes())]);

        assert!(result.is_err());
        assert!(names(&out).is_empty());
    }

    #[test]
    fn error_message_mentions_validation() {
        let opf = opf(NAV_ITEM, "");
        let nav = nav_doc("<ol></ol>");
        let (result, _) = run(&opf, &[("nav.xhtml", nav.as_bytes())]);

        assert!(result.unwrap_err().to_string().contains("validate"));
    }
}