//! S1-S4, O4 and N2 spine repairs over an in-memory OPF string.

use super::*;

use xmltree::Element;

fn parse(xml: &str) -> Element {
    Element::parse(xml.as_bytes()).unwrap()
}

fn assert_same_xml(left: &str, right: &str) {
    assert_eq!(
        parse(left),
        parse(right),
        "XML documents differ structurally"
    );
}

pub fn item(id: &str) -> String {
    format!(r#"<item id="{id}" href="{id}.xhtml" media-type="application/xhtml+xml"/>"#)
}

pub fn itemref(idref: &str) -> String {
    format!(r#"<itemref idref="{idref}"/>"#)
}

fn run_fix_err(items: &[String], itemrefs: &[String]) -> Box<dyn std::error::Error> {
    fix_spine(opf(items, itemrefs)).unwrap_err()
}

pub fn opf(items: &[String], itemrefs: &[String]) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<package xmlns="http://www.idpf.org/2007/opf">
    <manifest>{}</manifest>
    <spine>{}</spine>
</package>"#,
        items.join("\n"),
        itemrefs.join("\n")
    )
}

fn spine_itemrefs(xml: &str) -> Vec<Option<String>> {
    let root = parse(xml);
    let spine = root.get_child("spine").unwrap();

    spine
        .children
        .iter()
        .filter_map(|node| node.as_element())
        .filter(|elem| elem.name == "itemref")
        .map(|elem| elem.attributes.get("idref").cloned())
        .collect()
}

fn round_trip(items: &[String], itemrefs: &[String]) -> String {
    let original = opf(items, itemrefs);

    let issues = validate_spine_issues(&original).unwrap();
    let fixed = fix_spine_issues(&original, issues).unwrap();

    assert!(
        validate_spine_issues(&fixed).unwrap().is_empty(),
        "fixing reported a document that still has issues: {fixed}"
    );

    fixed
}

// ------------------------------------------------------------
// S1: a spine with readable content
// ------------------------------------------------------------

#[test]
fn valid_spine_is_unchanged() {
    let original = opf(&[item("chapter")], &[itemref("chapter")]);

    let fixed = fix_spine(original.clone()).unwrap();

    assert_same_xml(&original, &fixed);
}

#[test]
fn missing_spine_is_refused() {
    let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<package xmlns="http://www.idpf.org/2007/opf">
    <manifest><item id="chapter" href="chapter.xhtml" media-type="application/xhtml+xml"/></manifest>
</package>"#;

    let error = fix_spine(xml.to_string()).unwrap_err();

    assert_eq!(error.to_string(), SpineError::MissingSpine.to_string());
}

#[test]
fn spine_without_itemrefs_is_refused() {
    let error = run_fix_err(&[item("chapter")], &[]);

    assert_eq!(error.to_string(), SpineError::EmptySpine.to_string());
}

#[test]
fn spine_that_is_all_dangling_is_refused() {
    let error = run_fix_err(&[item("chapter")], &[itemref("ghost")]);

    assert_eq!(error.to_string(), SpineError::EmptySpine.to_string());
}

// ------------------------------------------------------------
// S2: dangling idrefs
// ------------------------------------------------------------

#[test]
fn dangling_idref_is_dropped() {
    let fixed = round_trip(
        &[item("chapter")],
        &[itemref("chapter"), itemref("ghost")],
    );

    assert_eq!(spine_itemrefs(&fixed), vec![Some("chapter".to_string())]);
}

#[test]
fn itemref_without_idref_is_dropped() {
    let fixed = round_trip(
        &[item("chapter")],
        &[itemref("chapter"), r#"<itemref linear="no"/>"#.to_string()],
    );

    assert_eq!(spine_itemrefs(&fixed), vec![Some("chapter".to_string())]);
}

#[test]
fn several_drops_keep_document_order() {
    let fixed = round_trip(
        &[item("one"), item("two")],
        &[
            itemref("ghost-a"),
            itemref("one"),
            itemref("ghost-b"),
            itemref("two"),
            itemref("ghost-c"),
        ],
    );

    assert_eq!(
        spine_itemrefs(&fixed),
        vec![Some("one".to_string()), Some("two".to_string())]
    );
}

// ------------------------------------------------------------
// S3: non-linear itemrefs
// ------------------------------------------------------------

#[test]
fn non_linear_attribute_is_cleared() {
    let fixed = round_trip(
        &[item("chapter")],
        &[r#"<itemref idref="chapter" linear="no"/>"#.to_string()],
    );

    assert_same_xml(&fixed, &opf(&[item("chapter")], &[itemref("chapter")]));
}

#[test]
fn linear_attribute_is_left_alone() {
    let original = opf(
        &[item("chapter")],
        &[r#"<itemref idref="chapter" linear="yes"/>"#.to_string()],
    );

    let fixed = fix_spine(original.clone()).unwrap();

    assert_same_xml(&original, &fixed);
}

// ------------------------------------------------------------
// S4: duplicate idrefs
// ------------------------------------------------------------

#[test]
fn duplicate_idref_keeps_the_first() {
    let fixed = round_trip(
        &[item("chapter"), item("other")],
        &[itemref("chapter"), itemref("chapter"), itemref("other")],
    );

    assert_eq!(
        spine_itemrefs(&fixed),
        vec![Some("chapter".to_string()), Some("other".to_string())]
    );
}

#[test]
fn duplicate_and_dangling_are_dropped_together() {
    let fixed = round_trip(
        &[item("chapter")],
        &[itemref("chapter"), itemref("chapter"), itemref("ghost")],
    );

    assert_eq!(spine_itemrefs(&fixed), vec![Some("chapter".to_string())]);
}

// ------------------------------------------------------------
// N2: the nav document is not a chapter
// ------------------------------------------------------------

#[test]
fn nav_itemref_is_dropped() {
    let fixed = round_trip(
        &[item("chapter"), item("nav")],
        &[itemref("chapter"), itemref("nav")],
    );

    assert_eq!(spine_itemrefs(&fixed), vec![Some("chapter".to_string())]);
}

// ------------------------------------------------------------
// O4: exactly one spine
// ------------------------------------------------------------

#[test]
fn single_spine_is_not_rewritten_by_the_merge() {
    let original = opf(&[item("chapter")], &[itemref("chapter")]);

    let merged = merge_spines(&original).unwrap();

    assert_same_xml(&original, &merged);
}

#[test]
fn extra_spines_are_folded_into_the_first() {
    let original = r#"<?xml version="1.0" encoding="UTF-8"?>
<package xmlns="http://www.idpf.org/2007/opf">
    <manifest>
        <item id="one" href="one.xhtml" media-type="application/xhtml+xml"/>
        <item id="two" href="two.xhtml" media-type="application/xhtml+xml"/>
        <item id="three" href="three.xhtml" media-type="application/xhtml+xml"/>
    </manifest>
    <spine><itemref idref="one"/></spine>
    <spine><itemref idref="two"/><itemref idref="one"/></spine>
    <spine><itemref idref="three"/></spine>
</package>"#;

    let merged = merge_spines(original).unwrap();
    let package = parse(&merged);

    let spines: Vec<&Element> = package
        .children
        .iter()
        .filter_map(|node| node.as_element())
        .filter(|elem| elem.name == "spine")
        .collect();

    assert_eq!(spines.len(), 1, "O4: expected exactly one spine");
    assert_eq!(
        spine_itemrefs(&merged),
        vec![
            Some("one".to_string()),
            Some("two".to_string()),
            Some("three".to_string())
        ]
    );
}

#[test]
fn merged_spine_keeps_the_first_spine_attributes() {
    let original = r#"<?xml version="1.0" encoding="UTF-8"?>
<package xmlns="http://www.idpf.org/2007/opf">
    <manifest>
        <item id="one" href="one.xhtml" media-type="application/xhtml+xml"/>
        <item id="two" href="two.xhtml" media-type="application/xhtml+xml"/>
    </manifest>
    <spine page-progression-direction="LTR"><itemref idref="one"/></spine>
    <spine page-progression-direction="RTL"><itemref idref="two"/></spine>
</package>"#;

    let merged = merge_spines(original).unwrap();
    let package = parse(&merged);
    let spine = package.get_child("spine").unwrap();

    assert_eq!(
        spine.attributes.get("page-progression-direction").map(String::as_str),
        Some("LTR")
    );
}

#[test]
fn fix_spine_merges_before_repairing() {
    let original = r#"<?xml version="1.0" encoding="UTF-8"?>
<package xmlns="http://www.idpf.org/2007/opf">
    <manifest>
        <item id="one" href="one.xhtml" media-type="application/xhtml+xml"/>
    </manifest>
    <spine><itemref idref="one"/></spine>
    <spine><itemref idref="one"/><itemref idref="ghost"/></spine>
</package>"#;

    let fixed_raw = fix_spine(original.to_string()).unwrap();

    assert_eq!(spine_itemrefs(&fixed_raw), vec![Some("one".to_string())]);

    let package = parse(&fixed_raw);
    assert_eq!(
        package.children.iter().filter(|node| is_spine(node)).count(),
        1,
        "O4: expected exactly one spine"
    );
}

// ------------------------------------------------------------
// Document shape
// ------------------------------------------------------------

#[test]
fn manifest_and_metadata_are_untouched() {
    let original = r#"<?xml version="1.0" encoding="UTF-8"?>
<package xmlns="http://www.idpf.org/2007/opf" unique-identifier="bookid">
    <metadata><dc:title xmlns:dc="http://purl.org/dc/elements/1.1/">Title</dc:title></metadata>
    <manifest>
        <item id="chapter" href="chapter.xhtml" media-type="application/xhtml+xml"/>
        <item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/>
    </manifest>
    <spine><itemref idref="chapter"/><itemref idref="nav"/></spine>
</package>"#;

    let fixed = fix_spine(original.to_string()).unwrap();
    let fixed_root = parse(&fixed);
    let original_root = parse(original);

    assert_eq!(
        fixed_root.get_child("metadata"),
        original_root.get_child("metadata")
    );
    assert_eq!(
        fixed_root.get_child("manifest"),
        original_root.get_child("manifest")
    );
}

#[test]
fn spine_attributes_survive_repair() {
    let original = r#"<?xml version="1.0" encoding="UTF-8"?>
<package xmlns="http://www.idpf.org/2007/opf">
    <manifest><item id="chapter" href="chapter.xhtml" media-type="application/xhtml+xml"/></manifest>
    <spine toc="ncx" page-progression-direction="RTL"><itemref idref="chapter"/><itemref idref="ghost"/></spine>
</package>"#;

    let fixed = fix_spine(original.to_string()).unwrap();
    let package = parse(&fixed);
    let spine = package.get_child("spine").unwrap();

    assert_eq!(spine.attributes.get("toc").map(String::as_str), Some("ncx"));
    assert_eq!(
        spine.attributes.get("page-progression-direction").map(String::as_str),
        Some("RTL")
    );
}

#[test]
fn fixing_twice_changes_nothing() {
    let original = opf(
        &[item("chapter"), item("nav")],
        &[
            itemref("ghost"),
            itemref("chapter"),
            itemref("chapter"),
            itemref("nav"),
            r#"<itemref idref="chapter" linear="no"/>"#.to_string(),
        ],
    );

    let once = fix_spine(original).unwrap();
    let twice = fix_spine(once.clone()).unwrap();

    assert_same_xml(&once, &twice);
}

#[test]
fn malformed_xml_returns_error() {
    let error = fix_spine("<package><spine>".to_string()).unwrap_err();

    assert!(!error.to_string().is_empty());
}
