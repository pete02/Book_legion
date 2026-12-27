use std::{fs::File, io::Write};

use zip::{AesMode, CompressionMethod, ZipWriter, write::SimpleFileOptions};

use crate::verifier::{archive::verify_archive, helpers};

const MIMETYPE: (&str, &[u8]) = ("mimetype", b"application/epub+zip");

fn stored() -> SimpleFileOptions {
    SimpleFileOptions::default().compression_method(CompressionMethod::Stored)
}

fn zip_with_mimetype_and(add: impl FnOnce(&mut ZipWriter<File>)) -> File {
    let mut writer = ZipWriter::new(tempfile::tempfile().unwrap());
    writer.start_file(MIMETYPE.0, stored()).unwrap();
    writer.write_all(MIMETYPE.1).unwrap();
    add(&mut writer);
    writer.finish().unwrap()
}

fn zip_with_entry(name: &str) -> File {
    helpers::test_helpers::write_zip(&[MIMETYPE, (name, b"x")])
}

#[test]
fn non_zip_file_is_rejected(){
    let file=tempfile::tempfile().unwrap();
    assert!(verify_archive(file).is_err())
}

#[test]
fn normal_zip_is_accepted(){
    let zip=helpers::test_helpers::write_zip(&[("mimetype",b"application/epub+zip")]);
    let res=verify_archive(zip);
    assert!(res.is_ok());
    assert!(res.unwrap().by_path("mimetype").is_ok())
}

#[test]
fn zip_without_mimetype_is_rejected(){
    let zip=helpers::test_helpers::write_zip(&[("test",b"application/epub+zip")]);
    assert!(verify_archive(zip).is_err())
}

#[test]
fn zip_with_incorrect_mimetype_as_first_element_is_rejected(){
    let zip=helpers::test_helpers::write_zip(&[("mimetypes",b"zip")]);
    assert!(verify_archive(zip).is_err())
}

#[test]
fn backslashes_are_normalized(){
    let mut zip=verify_archive(zip_with_entry("a\\b")).unwrap();
    assert!(zip.by_name("a/b").is_ok());
    assert!(zip.by_name("a\\b").is_err())
}

#[test]
fn colliding_names_after_normalization_are_rejected(){
    let zip=helpers::test_helpers::write_zip(&[MIMETYPE,("a/b",b"1"),("a\\b",b"2")]);
    assert!(verify_archive(zip).is_err())
}

#[test]
fn unsafe_names_are_rejected(){
    for name in ["/a","C:\\a","../a","a/../../b","..\\a","a\0b","a\nb"] {
        assert!(verify_archive(zip_with_entry(name)).is_err(),"{name:?}")
    }
}

#[test]
fn symlink_is_rejected(){
    let zip=zip_with_mimetype_and(|writer| writer.add_symlink("link","target",stored()).unwrap());
    assert!(verify_archive(zip).is_err())
}

#[test]
fn encrypted_entry_is_rejected(){
    let zip=zip_with_mimetype_and(|writer| {
        writer.start_file("secret",stored().with_aes_encryption(AesMode::Aes256,"pw")).unwrap();
        writer.write_all(b"x").unwrap();
    });
    assert!(verify_archive(zip).is_err())
}

#[test]
fn highly_compressed_entry_is_rejected(){
    let zip=zip_with_mimetype_and(|writer| {
        writer.start_file("bomb",SimpleFileOptions::default()).unwrap();
        writer.write_all(&vec![0;1024*1024]).unwrap();
    });
    assert!(verify_archive(zip).is_err())
}

#[test]
fn too_many_entries_are_rejected(){
    let zip=zip_with_mimetype_and(|writer| {
        for index in 0..10_000 {
            writer.start_file(index.to_string(),stored()).unwrap();
        }
    });
    assert!(verify_archive(zip).is_err())
}

#[test]
fn mimetype_not_first_is_rejected(){
    let zip=helpers::test_helpers::write_zip(&[("a",b"x"),MIMETYPE]);
    assert!(verify_archive(zip).is_err())
}
