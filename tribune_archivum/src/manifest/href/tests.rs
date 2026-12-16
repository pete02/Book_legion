//! M2: every href is a normalized relative path.

#[cfg(test)]
mod tests {
    use crate::manifest::href::normalize_href;
    use crate::manifest::href::{validate_element_hrefs, fix_element_hrefs, HrefIssue};
    use std::io::{Seek, SeekFrom, Write};
    use zip::{write::SimpleFileOptions, ZipWriter};
    use zip::ZipArchive;
    use std::fs::File;
    use xmltree::{Element, XMLNode};

    const OPF_DIR: &str = "OEBPS";

    

    fn verify(items: &str, entry_names: &[&str]) -> Vec<(usize, HrefIssue)> {
        let entries: Vec<(&str, &[u8])> = entry_names
            .iter()
            .map(|name| (*name, b"content".as_slice()))
            .collect();

        validate_element_hrefs(&manifest(items), OPF_DIR, &mut make_zip(&entries))
            .unwrap()
    }

    /// Runs `normalize_href` against a ZIP containing the given entries.
    fn normalize(href: &str, entry_names: &[&str]) -> Option<(String, String)> {
        let entries: Vec<(&str, &[u8])> = entry_names
            .iter()
            .map(|name| (*name, b"content".as_slice()))
            .collect();

        normalize_href(OPF_DIR, href, &mut make_zip(&entries))
    }

    /// The expected result of a successful normalization.
    fn normalized(entry_name: &str, href: &str) -> Option<(String, String)> {
        Some((entry_name.to_string(), href.to_string()))
    }

    pub fn manifest(items: &str) -> String {
        format!("<package><manifest>{items}</manifest></package>")
    }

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

    
    pub fn parse_items(xml: &str) -> Vec<Element> {
        let root = Element::parse(xml.as_bytes()).unwrap();
        let manifest = root.get_child("manifest").unwrap();

        manifest
            .children
            .iter()
            .filter_map(|node| match node {
                XMLNode::Element(elem) if elem.name == "item" => {
                    Some(elem.clone())
                }
                _ => None,
            })
            .collect()
    }


    pub fn attr<'a>(item: &'a Element, name: &str) -> &'a str {
        item.attributes.get(name).unwrap()
    }

    #[test]
    fn decodes_percent_encoded_hrefs() {
        assert_eq!(
            normalize("Chapter%20One.xhtml", &["OEBPS/Chapter One.xhtml"]),
            normalized("OEBPS/Chapter One.xhtml", "Chapter%20One.xhtml"),
        );
    }

    #[test]
    fn corrects_href_case() {
        assert_eq!(
            normalize("chapter.xhtml", &["OEBPS/Chapter.xhtml"]),
            normalized("OEBPS/Chapter.xhtml", "Chapter.xhtml"),
        );
    }

    #[test]
    fn normalizes_current_directory_components() {
        assert_eq!(
            normalize("./chapter.xhtml", &["OEBPS/chapter.xhtml"]),
            normalized("OEBPS/chapter.xhtml", "chapter.xhtml"),
        );
    }

    #[test]
    fn resolves_parent_components_within_zip_root() {
        assert_eq!(
            normalize("../Images/cover.png", &["Images/cover.png"]),
            normalized("Images/cover.png", "../Images/cover.png"),
        );
    }

    #[test]
    fn rejects_paths_escaping_zip_root() {
        // The entry exists, so clamping the path at the root would wrongly match it.
        assert_eq!(normalize("../../secret.txt", &["secret.txt"]), None);
    }

    #[test]
    fn removes_href_fragments() {
        assert_eq!(
            normalize("chapter.xhtml#section1", &["OEBPS/chapter.xhtml"]),
            normalized("OEBPS/chapter.xhtml", "chapter.xhtml"),
        );
    }

    #[test]
    fn rejects_unresolvable_hrefs() {
        assert_eq!(normalize("missing.xhtml", &[]), None);
    }




    #[test]
    fn verify_reports_nothing_for_normalized_href() {
        let issues = verify(
            r#"<item href="chapter.xhtml"/>"#,
            &["OEBPS/chapter.xhtml"],
        );

        assert_eq!(issues, vec![]);
    }

    #[test]
    fn verify_reports_missing_href() {
        let issues = verify(r#"<item id="chapter"/>"#, &[]);

        assert_eq!(issues, vec![(0, HrefIssue::Missing)]);
    }

    #[test]
    fn verify_reports_unresolvable_href() {
        let issues = verify(r#"<item href="missing.xhtml"/>"#, &[]);

        assert_eq!(
            issues,
            vec![(0, HrefIssue::Unresolvable { href: "missing.xhtml".into() })],
        );
    }

    #[test]
    fn verify_reports_href_needing_normalization() {
        let issues = verify(
            r#"<item href="./chapter.xhtml#top"/>"#,
            &["OEBPS/Chapter.xhtml"],
        );

        assert_eq!(
            issues,
            vec![(
                0,
                HrefIssue::NotNormalized {
                    href: "./chapter.xhtml#top".into(),
                    new_href: "Chapter.xhtml".into(),
                },
            )],
        );
    }

    #[test]
    fn verify_reports_later_duplicate_after_normalization() {
        let issues = verify(
            r#"<item href="chapter.xhtml"/><item href="./chapter.xhtml"/>"#,
            &["OEBPS/chapter.xhtml"],
        );

        assert_eq!(
            issues,
            vec![(1, HrefIssue::Duplicate { href: "chapter.xhtml".into() })],
        );
    }

    #[test]
    fn verify_reports_all_issues_with_child_indices() {
        let issues = verify(
            r#"<other/><item/><item href="good.xhtml"/><item href="missing.xhtml"/>"#,
            &["OEBPS/good.xhtml"],
        );

        assert_eq!(
            issues,
            vec![
                (1, HrefIssue::Missing),
                (3, HrefIssue::Unresolvable { href: "missing.xhtml".into() }),
            ],
        );
    }

    #[test]
    fn verify_fails_without_manifest() {
        let result = validate_element_hrefs("<package/>", OPF_DIR, &mut make_zip(&[]));

        assert!(result.is_err());
    }

    #[test]
    fn verify_fails_on_malformed_xml() {
        let result = validate_element_hrefs("<package>", OPF_DIR, &mut make_zip(&[]));

        assert!(result.is_err());
    }
    // ---------------------------------------------------------
    // M5: Remote resources
    // ---------------------------------------------------------

    const REMOTE_HREFS: [&str; 5] = [
        "http://example.com/image.png",
        "https://example.com/image.png",
        "//example.com/image.png",
        "ftp://example.com/image.png",
        "data:image/png;base64,AAAA",
    ];

    /// The entry a remote href would match if it were treated as a local path.
    fn decoy_entry(href: &str) -> String {
        let parts: Vec<&str> = href.split('/').filter(|part| !part.is_empty()).collect();
        format!("{OPF_DIR}/{}", parts.join("/"))
    }

    #[test]
    fn verify_reports_remote_resources() {
        for href in REMOTE_HREFS {
            // The decoy ensures rejection isn't just due to a missing entry.
            let decoy = decoy_entry(href);
            let issues = verify(&format!(r#"<item href="{href}"/>"#), &[decoy.as_str()]);

            assert_eq!(
                issues,
                vec![(0, HrefIssue::Unresolvable { href: href.into() })],
                "href: {href}",
            );
        }
    }

    #[test]
    fn round_trip_drops_remote_resources() {
        for href in REMOTE_HREFS {
            let decoy = decoy_entry(href);
            let fixed = round_trip(
                &format!(r#"<item id="local" href="chapter.xhtml"/><item id="remote" href="{href}"/>"#),
                &["OEBPS/chapter.xhtml", decoy.as_str()],
                vec![(1, HrefIssue::Unresolvable { href: href.into() })],
            );

            assert_eq!(ids(&fixed), ["local"], "href: {href}");
        }
    }

    #[test]
    fn verify_accepts_local_relative_resources() {
        let issues = verify(
            r#"<item href="chapter.xhtml"/><item href="Images/cover.png"/>"#,
            &["OEBPS/chapter.xhtml", "OEBPS/Images/cover.png"],
        );

        assert_eq!(issues, vec![]);
    }


    /// Applies the issues to a manifest containing `items`.
    fn fix(items: &str, issues: Vec<(usize, HrefIssue)>) -> String {
        fix_element_hrefs(&manifest(items), issues).unwrap()
    }

    /// The IDs of the remaining items, in document order.
    fn ids(xml: &str) -> Vec<String> {
        parse_items(xml)
            .iter()
            .map(|item| attr(item, "id").to_string())
            .collect()
    }

    /// Runs verify -> fix -> verify.
    ///
    /// Asserts that the first verification returns `expected` and that
    /// the second one finds nothing. Returns the fixed XML.
    fn round_trip(
        items: &str,
        entry_names: &[&str],
        expected: Vec<(usize, HrefIssue)>,
    ) -> String {
        assert!(!expected.is_empty(), "a round trip needs something to fix");

        let entries: Vec<(&str, &[u8])> = entry_names
            .iter()
            .map(|name| (*name, b"content".as_slice()))
            .collect();
        let mut zip = make_zip(&entries);
        let xml = manifest(items);

        let issues = validate_element_hrefs(&xml, OPF_DIR, &mut zip).unwrap();
        assert_eq!(issues, expected, "first verification");

        let fixed = fix_element_hrefs(&xml, issues).unwrap();

        let remaining = validate_element_hrefs(&fixed, OPF_DIR, &mut zip).unwrap();
        assert_eq!(remaining, vec![], "second verification of: {fixed}");

        fixed
    }

    // ---------------------------------------------------------
    // fix_element_hrefs alone
    // ---------------------------------------------------------

    #[test]
    fn no_issues_keeps_items_unchanged() {
        let result = fix(r#"<item id="a" href="./a.xhtml"/>"#, vec![]);
        let items = parse_items(&result);

        assert_eq!(items.len(), 1);
        assert_eq!(attr(&items[0], "href"), "./a.xhtml");
    }

    #[test]
    fn removes_item_with_missing_href() {
        let result = fix(
            r#"<item id="a"/><item id="b" href="b.xhtml"/>"#,
            vec![(0, HrefIssue::Missing)],
        );

        assert_eq!(ids(&result), ["b"]);
    }

    #[test]
    fn removes_unresolvable_item() {
        let result = fix(
            r#"<item id="a" href="a.xhtml"/><item id="b" href="b.xhtml"/>"#,
            vec![(1, HrefIssue::Unresolvable { href: "b.xhtml".into() })],
        );

        assert_eq!(ids(&result), ["a"]);
    }

    #[test]
    fn removes_only_the_reported_duplicate() {
        let result = fix(
            r#"<item id="a" href="a.xhtml"/><item id="b" href="a.xhtml"/>"#,
            vec![(1, HrefIssue::Duplicate { href: "a.xhtml".into() })],
        );

        assert_eq!(ids(&result), ["a"]);
    }

    #[test]
    fn replaces_href_and_keeps_other_attributes() {
        let result = fix(
            r#"<item id="a" href="./a.xhtml" media-type="application/xhtml+xml"/>"#,
            vec![(
                0,
                HrefIssue::NotNormalized {
                    href: "./a.xhtml".into(),
                    new_href: "a.xhtml".into(),
                },
            )],
        );
        let items = parse_items(&result);

        assert_eq!(items.len(), 1);
        assert_eq!(attr(&items[0], "id"), "a");
        assert_eq!(attr(&items[0], "href"), "a.xhtml");
        assert_eq!(attr(&items[0], "media-type"), "application/xhtml+xml");
    }

    #[test]
    fn removals_do_not_shift_pending_indices() {
        let result = fix(
            r#"<item id="a"/><item id="b" href="b"/><item id="c"/><item id="d" href="./d"/><item id="e" href="e"/>"#,
            vec![
                (0, HrefIssue::Missing),
                (2, HrefIssue::Missing),
                (
                    3,
                    HrefIssue::NotNormalized {
                        href: "./d".into(),
                        new_href: "d".into(),
                    },
                ),
            ],
        );
        let items = parse_items(&result);

        assert_eq!(ids(&result), ["b", "d", "e"]);
        assert_eq!(attr(&items[1], "href"), "d");
    }

    #[test]
    fn preserves_elements_outside_and_inside_manifest() {
        let xml = r#"<package><metadata/><manifest><other/><item id="a"/></manifest><spine/></package>"#;

        let result = fix_element_hrefs(xml, vec![(1, HrefIssue::Missing)]).unwrap();
        let root = Element::parse(result.as_bytes()).unwrap();

        assert!(root.get_child("metadata").is_some());
        assert!(root.get_child("spine").is_some());
        assert!(root
            .get_child("manifest")
            .unwrap()
            .get_child("other")
            .is_some());
        assert!(parse_items(&result).is_empty());
    }

    #[test]
    fn fails_on_out_of_bounds_index() {
        let result = fix_element_hrefs(&manifest("<item/>"), vec![(1, HrefIssue::Missing)]);

        assert!(result.is_err());
    }

    #[test]
    fn fails_when_index_is_not_an_element() {
        let result = fix_element_hrefs(
            &manifest("text<item/>"),
            vec![(0, HrefIssue::Missing)],
        );

        assert!(result.is_err());
    }

    #[test]
    fn fails_without_manifest() {
        assert!(fix_element_hrefs("<package/>", vec![]).is_err());
    }

    #[test]
    fn fails_on_malformed_xml() {
        assert!(fix_element_hrefs("<package>", vec![]).is_err());
    }

    // ---------------------------------------------------------
    // verify -> fix -> verify
    // ---------------------------------------------------------

    #[test]
    fn round_trip_normalizes_hrefs() {
        let cases = [
            ("Chapter One.xhtml", "OEBPS/Chapter One.xhtml", "Chapter%20One.xhtml"),
            ("chapter.xhtml", "OEBPS/Chapter.xhtml", "Chapter.xhtml"),
            ("./chapter.xhtml", "OEBPS/chapter.xhtml", "chapter.xhtml"),
            ("chapter.xhtml#top", "OEBPS/chapter.xhtml", "chapter.xhtml"),
            ("../OEBPS/chapter.xhtml", "OEBPS/chapter.xhtml", "chapter.xhtml"),
        ];

        for (href, entry, new_href) in cases {
            let fixed = round_trip(
                &format!(r#"<item id="a" href="{href}"/>"#),
                &[entry],
                vec![(
                    0,
                    HrefIssue::NotNormalized {
                        href: href.into(),
                        new_href: new_href.into(),
                    },
                )],
            );

            assert_eq!(attr(&parse_items(&fixed)[0], "href"), new_href);
        }
    }

    #[test]
    fn round_trip_handles_mixed_issues() {
        let fixed = round_trip(
            concat!(
                r#"<item id="good" href="good.xhtml"/>"#,
                r#"<item id="no-href"/>"#,
                r#"<item id="fragment" href="./chapter.xhtml#top"/>"#,
                r#"<item id="remote" href="https://example.com/a.png"/>"#,
                r#"<item id="duplicate" href="chapter.xhtml"/>"#,
                r#"<item id="case" href="images/COVER.png"/>"#,
                r#"<item id="missing" href="missing.xhtml"/>"#,
            ),
            &[
                "OEBPS/good.xhtml",
                "OEBPS/chapter.xhtml",
                "OEBPS/Images/cover.png",
            ],
            vec![
                (1, HrefIssue::Missing),
                (
                    2,
                    HrefIssue::NotNormalized {
                        href: "./chapter.xhtml#top".into(),
                        new_href: "chapter.xhtml".into(),
                    },
                ),
                (
                    3,
                    HrefIssue::Unresolvable {
                        href: "https://example.com/a.png".into(),
                    },
                ),
                (4, HrefIssue::Duplicate { href: "chapter.xhtml".into() }),
                (
                    5,
                    HrefIssue::NotNormalized {
                        href: "images/COVER.png".into(),
                        new_href: "Images/cover.png".into(),
                    },
                ),
                (6, HrefIssue::Unresolvable { href: "missing.xhtml".into() }),
            ],
        );
        let items = parse_items(&fixed);

        assert_eq!(ids(&fixed), ["good", "fragment", "case"]);
        assert_eq!(attr(&items[1], "href"), "chapter.xhtml");
        assert_eq!(attr(&items[2], "href"), "Images/cover.png");
    }

    #[test]
    fn keeps_encoded_special_characters_valid() {
        let cases = [
            ("a%23b.xhtml", "OEBPS/a#b.xhtml"),
            ("a%2541.xhtml", "OEBPS/a%41.xhtml"),
            ("a%3Ab.xhtml", "OEBPS/a:b.xhtml"),
            ("a%3Fb.xhtml", "OEBPS/a?b.xhtml"),
        ];

        for (href, entry) in cases {
            // Already canonical, so there's nothing to fix.
            assert_eq!(normalize(href, &[entry]), normalized(entry, href));
        }
    }
        // ---------------------------------------------------------
    // OPF at the ZIP root
    // ---------------------------------------------------------

    #[test]
    fn resolves_hrefs_from_zip_root() {
        let mut zip = make_zip(&[("Text/chapter.xhtml", b"content")]);

        assert_eq!(
            normalize_href("", "./Text/chapter.xhtml", &mut zip),
            normalized("Text/chapter.xhtml", "Text/chapter.xhtml"),
        );
    }

    #[test]
    fn rejects_parent_component_from_zip_root() {
        let mut zip = make_zip(&[("chapter.xhtml", b"content")]);

        assert_eq!(normalize_href("", "../chapter.xhtml", &mut zip), None);
    }

    // ---------------------------------------------------------
    // Matching
    // ---------------------------------------------------------

    #[test]
    fn prefers_exact_case_match() {
        // The wrong-case entry comes first, so "first match" would fail.
        let entries = ["OEBPS/Chapter.xhtml", "OEBPS/chapter.xhtml"];

        assert_eq!(
            normalize("chapter.xhtml", &entries),
            normalized("OEBPS/chapter.xhtml", "chapter.xhtml"),
        );
    }

    #[test]
    fn rejects_hrefs_that_name_no_file() {
        for href in ["", "#top", ".", "images", "images/"] {
            assert_eq!(
                normalize(href, &["OEBPS/images/a.png"]),
                None,
                "href: {href:?}",
            );
        }
    }

    #[test]
    fn rejects_absolute_paths() {
        let entries = ["chapter.xhtml", "OEBPS/chapter.xhtml"];

        assert_eq!(normalize("/chapter.xhtml", &entries), None);
    }

    // ---------------------------------------------------------
    // Encoding
    // ---------------------------------------------------------

    #[test]
    fn encodes_non_ascii_hrefs() {
        for href in ["é.xhtml", "%C3%A9.xhtml"] {
            assert_eq!(
                normalize(href, &["OEBPS/é.xhtml"]),
                normalized("OEBPS/é.xhtml", "%C3%A9.xhtml"),
                "href: {href}",
            );
        }
    }

    #[test]
    fn rejects_bad_percent_sequences_without_panicking() {
        for href in ["%", "%zz.xhtml", "%FF.xhtml"] {
            assert_eq!(normalize(href, &[]), None, "href: {href}");
        }
    }
}


