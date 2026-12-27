mod tests;
use roxmltree::{Document, Error, Node, ParsingOptions};

pub fn convert_ncx_to_nav(ncx: &str) -> Result<String, Error> {
    let document = parse_ncx(ncx)?;
    let entries = document
        .descendants()
        .find(|node| is_element(*node, "navMap"))
        .map(render_entries)
        .unwrap_or_default();
    Ok(render_nav_document(&entries))
}

/// DTDs are allowed because EPUB 2 NCX files commonly declare the DAISY doctype.
fn parse_ncx(ncx: &str) -> Result<Document<'_>, Error> {
    let options = ParsingOptions {
        allow_dtd: true,
        ..ParsingOptions::default()
    };
    Document::parse_with_options(ncx, options)
}

fn render_entries(parent: Node) -> String {
    child_elements(parent, "navPoint")
        .map(render_entry)
        .collect()
}

fn render_entry(nav_point: Node) -> String {
    let href = escape_xml(target_of(nav_point));
    let label = escape_xml(label_of(nav_point));
    let sublist = render_sublist(nav_point);
    format!("<li><a href=\"{href}\">{label}</a>{sublist}</li>")
}

fn render_sublist(nav_point: Node) -> String {
    let entries = render_entries(nav_point);
    if entries.is_empty() {
        entries
    } else {
        format!("<ol>{entries}</ol>")
    }
}

fn target_of<'a>(nav_point: Node<'a, '_>) -> &'a str {
    child_elements(nav_point, "content")
        .find_map(|content| content.attribute("src"))
        .unwrap_or_default()
}

fn label_of<'a>(nav_point: Node<'a, '_>) -> &'a str {
    child_elements(nav_point, "navLabel")
        .flat_map(|nav_label| child_elements(nav_label, "text"))
        .find_map(|text| text.text())
        .unwrap_or_default()
}

fn child_elements<'a, 'input>(
    parent: Node<'a, 'input>,
    name: &'static str,
) -> impl Iterator<Item = Node<'a, 'input>> {
    parent
        .children()
        .filter(move |child| is_element(*child, name))
}

fn is_element(node: Node, name: &str) -> bool {
    node.is_element() && node.tag_name().name() == name
}

fn escape_xml(raw: &str) -> String {
    raw.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub fn render_nav_document(entries: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE html>
<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops">
<head><title>Table of Contents</title></head>
<body>
<nav epub:type="toc"><ol>{entries}</ol></nav>
</body>
</html>
"#
    )
}