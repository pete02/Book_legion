// Assumed signature (adjust to your crate):
//
// fn convert_ncx_to_nav(ncx: &str) -> Result<String, E>;   // E: Debug

#[cfg(test)]
mod tests {
    use super::*;
    use roxmltree::{Document, Node, ParsingOptions};
    use crate::nav::toc_to_nav::convert_ncx_to_nav; 

    const XHTML: &str = "http://www.w3.org/1999/xhtml";
    const OPS: &str = "http://www.idpf.org/2007/ops";

    #[derive(Debug, PartialEq)]
    struct Entry {
        href: String,
        label: String,
        children: Vec<Entry>,
    }

    fn entry(href: &str, label: &str, children: Vec<Entry>) -> Entry {
        Entry { href: href.into(), label: label.into(), children }
    }

    fn leaf(href: &str, label: &str) -> Entry {
        entry(href, label, vec![])
    }

    fn ncx(nav_points: &str) -> String {
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<ncx xmlns="http://www.daisy.org/z3986/2005/ncx/" version="2005-1">
  <head/>
  <docTitle><text>Test</text></docTitle>
  <navMap>{nav_points}</navMap>
</ncx>"#
        )
    }

    fn point(id: u32, label: &str, src: &str, children: &str) -> String {
        format!(
            r#"<navPoint id="p{id}" playOrder="{id}"><navLabel><text>{label}</text></navLabel><content src="{src}"/>{children}</navPoint>"#
        )
    }

    fn convert(input: &str) -> String {
        convert_ncx_to_nav(input).expect("conversion failed")
    }

    fn elements<'a, 'i>(node: Node<'a, 'i>, name: &'static str) -> Vec<Node<'a, 'i>> {
        node.children().filter(|n| n.has_tag_name((XHTML, name))).collect()
    }

    fn read_list(ol: Node) -> Vec<Entry> {
        elements(ol, "li")
            .into_iter()
            .map(|li| {
                let links = elements(li, "a");
                assert_eq!(links.len(), 1, "each li needs exactly one a");
                let lists = elements(li, "ol");
                assert!(lists.len() <= 1, "at most one nested ol per li");
                Entry {
                    href: links[0].attribute("href").expect("missing href").into(),
                    label: links[0].text().unwrap_or("").into(),
                    children: lists.first().map(|l| read_list(*l)).unwrap_or_default(),
                }
            })
            .collect()
    }

    fn toc(nav: &str) -> Vec<Entry> {
        let options = ParsingOptions { allow_dtd: true, ..Default::default() };
        let doc = Document::parse_with_options(nav, options).expect("output is not well-formed XML");
        assert!(doc.root_element().has_tag_name((XHTML, "html")));
        let navs: Vec<_> = doc
            .descendants()
            .filter(|n| n.has_tag_name((XHTML, "nav")))
            .collect();
        assert_eq!(navs.len(), 1);
        assert_eq!(navs[0].attribute((OPS, "type")), Some("toc"));
        let lists = elements(navs[0], "ol");
        assert_eq!(lists.len(), 1);
        read_list(lists[0])
    }

    #[test]
    fn converts_single_nav_point() {
        let input = ncx(&point(1, "Test Chapter", "chapter1.xhtml", ""));
        assert_eq!(toc(&convert(&input)), vec![leaf("chapter1.xhtml", "Test Chapter")]);
    }

    #[test]
    fn nests_child_nav_points() {
        let grandchild = point(3, "Sub", "c1.xhtml#sub", "");
        let child = point(2, "Section", "c1.xhtml#sec", &grandchild);
        let input = ncx(&point(1, "Part", "c1.xhtml", &child));
        assert_eq!(
            toc(&convert(&input)),
            vec![entry(
                "c1.xhtml",
                "Part",
                vec![entry("c1.xhtml#sec", "Section", vec![leaf("c1.xhtml#sub", "Sub")])]
            )]
        );
    }

    #[test]
    fn keeps_document_order_of_siblings() {
        // playOrder deliberately disagrees with document order
        let input = ncx(&format!(
            "{}{}",
            point(2, "First", "b.xhtml", ""),
            point(1, "Second", "a.xhtml", "")
        ));
        assert_eq!(
            toc(&convert(&input)),
            vec![leaf("b.xhtml", "First"), leaf("a.xhtml", "Second")]
        );
    }

    #[test]
    fn keeps_fragment() {
        let input = ncx(&point(1, "Section", "chapter1.xhtml#section", ""));
        assert_eq!(toc(&convert(&input)), vec![leaf("chapter1.xhtml#section", "Section")]);
    }

    #[test]
    fn escapes_special_characters_in_label() {
        let input = ncx(&point(1, "Fish &amp; &lt;Chips&gt;", "c1.xhtml", ""));
        assert_eq!(toc(&convert(&input)), vec![leaf("c1.xhtml", "Fish & <Chips>")]);
    }

    #[test]
    fn rejects_malformed_xml() {
        let result = convert_ncx_to_nav("<ncx><navMap></ncx>");
        assert!(result.is_err());
    }
}