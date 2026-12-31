
use crate::verifier::nav::verify::{ValidationErrors, verify};
use crate::verifier::helpers::test_helpers::make_zip;

const NAV_DOC: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE html>
<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops">
    <head><title>Table of Contents</title></head>
    <body>
        <nav epub:type="toc">
            <ol>
                <li>
                    <a href="test.xhtml">test</a>
                </li>
            </ol>
        </nav>
    </body>
</html>"#;

const VALID_FILE:&str =r#"<?xml version='1.0' encoding='utf-8'?>
    <html xmlns="http://www.w3.org/1999/xhtml">
    <head>
        <title>Blameless</title>
        <meta content="http://www.w3.org/1999/xhtml; charset=utf-8" http-equiv="Content-Type"/><link href="stylesheet.css" type="text/css" rel="stylesheet"/><style type="text/css">
            @page { margin-bottom: 5.000000pt; margin-top: 5.000000pt; }</style></head>
    <body class="calibre">
    <div id="filepos7938" class="calibre1"><a class="calibre6"></a><a id="filepos7943" class="calibre6"></a><p class="calibre10"><span class="calibre16"><span class="bold">Acknowledgments</span></span></p><p class="calibre4">This book really wouldn’t have happened without Kristin, Devi, and Francesca. No, really, you’d be reading a big fat collection of blank pages right now. Thanks, ladies, I owe you all wine and cheese! Lots of cheese. And a million hugs to J. Daniel Sawyer, who was more helpful, more often, than he realized. </p><div class="calibre1"></div><div class="mbppagebreak" id="calibre_pb_4"></div></div></body>
    </html>
        "#;
mod verify_nav_structure{
    use xmltree::Element;
    use super::*;

      #[test]
    fn empty_string_returns_error(){
        let mut zip=make_zip(&[
            ("test.xhtml", b"test")
        ]);
        let res=verify("","" ,&mut zip);
        assert!(res.is_err());
    }

    #[test]
    fn malformed_string_returns_error(){
        let mut zip=make_zip(&[
            ("test.xhtml", b"test")
        ]);
        assert!(verify("asdasd", "", &mut zip).is_err())
    }


    #[test]
    fn nav_without_list_returns_no_list_error(){
        let nav=r#"<?xml version="1.0" encoding="UTF-8"?>
    <!DOCTYPE html>
    <html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops">
    <head><title>Table of Contents</title></head>
    <body><nav epub:type="toc"></nav></body>
    </html>
        "#;
        let mut zip=make_zip(&[
            ("test.xhtml", b"test")
        ]);
        let result=verify(nav,"nav.xhtml" ,&mut zip);

        assert!(result.is_ok());
        assert_eq!(result.unwrap(), ValidationErrors::NoList)
    }

    #[test]
    fn nav_without_items_returns_no_items_error(){
        let nav=r#"<?xml version="1.0" encoding="UTF-8"?>
    <!DOCTYPE html>
    <html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops">
    <head><title>Table of Contents</title></head>
    <body><nav epub:type="toc"><ol></ol></nav></body>
    </html>
        "#;
        let mut zip=make_zip(&[
            ("test.xhtml", b"test")
        ]);
        let result=verify(nav, "nav.xhtml",&mut zip);

        assert!(result.is_ok());
        assert_eq!(result.unwrap(), ValidationErrors::NoItems)
    }


    #[test]
    fn nav_without_links_returns_no_items_error(){
        let nav=r#"<?xml version="1.0" encoding="UTF-8"?>
    <!DOCTYPE html>
    <html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops">
    <head><title>Table of Contents</title></head>
    <body><nav epub:type="toc"><ol><li>test</li></ol></nav></body>
    </html>
        "#;

        let mut zip=make_zip(&[
            ("test.xhtml", b"test")
        ]);
        let result=verify(nav, "nav.xhtml",&mut zip);
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), ValidationErrors::NoItems);
    }



    #[test]
    fn nav_without_hrefs_returns_no_items_error(){
        let nav=r#"<?xml version="1.0" encoding="UTF-8"?>
    <!DOCTYPE html>
    <html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops">
    <head><title>Table of Contents</title></head>
    <body><nav epub:type="toc"><ol><li><a>test</a></li></ol></nav></body>
    </html>
        "#;

        let mut zip=make_zip(&[
            ("test.xhtml", b"test")
        ]);
        let result=verify(nav, "nav.xhtml",&mut zip);
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), ValidationErrors::NoItems);
    }


    #[test]
    fn nav_link_without_names_are_ginve_generic_name(){
        let nav=r#"<?xml version="1.0" encoding="UTF-8"?>
    <html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops">
    <head><title>Table of Contents</title></head>
    <body><nav epub:type="toc"><ol><li><a href="test.xhtml">   </a></li></ol></nav></body>
    </html>
        "#;

        let valid_nav=r#"<?xml version="1.0" encoding="UTF-8"?>
    <html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops">
    <head><title>Table of Contents</title></head>
    <body><nav epub:type="toc"><ol><li><a href="test.xhtml">Chapter 1</a></li></ol></nav></body>
    </html>
        "#;

        let mut zip=make_zip(&[
            ("test.xhtml", VALID_FILE.as_bytes())
        ]);
        
        let result=verify(nav,"nav.xhtml" ,&mut zip);

        let Ok(ValidationErrors::Valid(output)) =  result else {
            panic!("expected a valid nav: {:?}", result);
        };

        assert_eq!(
            Element::parse(output.as_bytes()).unwrap(),
            Element::parse(valid_nav.as_bytes()).unwrap(),
        );
        assert!(output.contains(r#"epub:type="toc""#), "output: {output}");
    }
}


mod verify_files{
    use super::*;
      #[test]
    fn nav_with_all_missing_files_returns_no_items_error(){
        let mut zip=make_zip(&[
            ("wrong.xhtml", b"test")
        ]);

        let res=verify(NAV_DOC,"nav.xhtml",&mut zip);
        assert!(res.is_ok(), "error: {}", res.unwrap_err());
        assert_eq!(res.unwrap(), ValidationErrors::NoItems)
    }

    #[test]
    fn nav_with_all_malformed_files_returns_no_items_error(){
        let mut zip=make_zip(&[
            ("test.xhtml", b"test")
        ]);

        let res=verify(NAV_DOC,"nav.xhtml",&mut zip);
        assert!(res.is_ok(), "error: {}", res.unwrap_err());
        assert_eq!(res.unwrap(), ValidationErrors::NoItems)
    }



    #[test]
    fn nav_with_malformed_files_returns_no_items_error(){
        let mut zip=make_zip(&[
            ("test.xhtml", b"test")
        ]);

        let res=verify(NAV_DOC, "nav.xhtml",&mut zip);
        assert!(res.is_ok());
        assert_eq!(res.unwrap(), ValidationErrors::NoItems);
    }

    #[test]
    fn nav_with_files_returns_no_errors(){
        let mut zip=make_zip(&[
            ("test.xhtml", VALID_FILE.as_bytes())
        ]);

        let res=verify(NAV_DOC,"nav.xhtml" ,&mut zip);
        let Ok(ValidationErrors::Valid(_))=res else{
            panic!("Res was not correct: {:?}",res);
        };
    }

    #[test]
    fn hrefs_are_resolved_relative_to_the_nav_file() {
        let nav = NAV_DOC.replace("test.xhtml", "../text/test.xhtml");
        let mut zip = make_zip(&[
            ("OEBPS/text/test.xhtml", VALID_FILE.as_bytes())
        ]);

        let res = verify(&nav, "OEBPS/nav/nav.xhtml", &mut zip);

        let Ok(ValidationErrors::Valid(output)) = res else {
            panic!("expected a valid nav: {res:?}");
        };
        assert!(output.contains(r#"href="../text/test.xhtml""#), "output: {output}");
    }
}



mod return_needed_children{
    use xmltree::Element;
    use crate::verifier::nav::verify::{clean_element};

    #[test]
    fn a_with_only_text_is_not_changed(){
        let text="<a>test</a>";
        let mut elem=Element::parse(text.as_bytes()).unwrap(); 
        let old=elem.clone();
        clean_element(&mut elem);
        assert_eq!(elem, old)
    }

    #[test]
    fn a_with_children_keeps_children(){
        let text="<a>test<span>test_span</span></a>";
        let mut elem=Element::parse(text.as_bytes()).unwrap();
        clean_element(&mut elem);
        assert!(elem.children.len()==2);
        let text_op=elem.get_text();
        assert!(text_op.is_some());
        assert_eq!(text_op.unwrap().to_string(), "test")
    }


    #[test]
    fn li_a_keeps_a(){
        let text="<li><a>test</a></li>";
        let mut elem=Element::parse(text.as_bytes()).unwrap();
        clean_element(&mut elem);
        assert!(elem.children.len()==1);
        let child_elem=elem.children[0].as_element().unwrap();
        assert_eq!(child_elem.name, "a");
    }

    #[test]
    fn li_with_a_and_span_keeps_only_a(){
        let text="<li><a>test</a><span>test</span></li>";
        let mut elem=Element::parse(text.as_bytes()).unwrap();
        clean_element(&mut elem);
        assert!(elem.children.len()==1);
        let child_elem=elem.children[0].as_element().unwrap();
        assert_eq!(child_elem.name, "a");
    }

    #[test]
    fn li_span_a_converts_to_li_a(){
        let text="<li><span><a>test</a></span></li>";
        let mut elem=Element::parse(text.as_bytes()).unwrap();
        clean_element(&mut elem);

        assert!(elem.children.len()==1);
        let child_elem=elem.children[0].as_element().unwrap();
        assert_eq!(child_elem.name, "a");
    }
}


mod flatmapping{
    use xmltree::Element;

    use super::*;

    fn wrap(nav_content: &str) -> String {
        format!(
            r#"<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops"><head><title>t</title></head><body><nav epub:type="toc">{nav_content}</nav></body></html>"#
        )
    }

    fn toc(xml: &str) -> Element {
        let root = Element::parse(xml.as_bytes()).unwrap();

        root.get_child("body").unwrap().get_child("nav").unwrap().clone()
    }
    
    fn body(xml: &str) -> Element {
        let root = Element::parse(xml.as_bytes()).unwrap();

        root.get_child("body").unwrap().clone()
    }

    fn assert_fixes(input: &str, expected: &str) {
        let mut zip = make_zip(&[
            ("a.xhtml", VALID_FILE.as_bytes()),
            ("b.xhtml", VALID_FILE.as_bytes()),
        ]);

        let result = verify(&wrap(&input.replace("\n", "").trim()), "nav.xhtml",&mut zip);

        let Ok(ValidationErrors::Valid(output)) = result else {
            panic!("expected a valid nav: {result:?}");
        };

        println!("{output}");
        assert_eq!(body(&output), body(&wrap(expected.replace("\n", "").trim())), "output: {output}");
    }

    const A: &str = r#"<a href="a.xhtml">A</a>"#;
    const B: &str = r#"<a href="b.xhtml">B</a>"#;


    #[test]
    fn multiple_lists_are_merged() {
        assert_fixes(
            &format!("
                <ol>
                    <li>{A}</li>
                </ol>
                <ol>
                    <li>{B}</li>
                </ol>"),
            &format!("
                <ol>
                    <li>{A}</li>
                    <li>{B}</li>
                </ol>"),
        );
    }

    #[test]
    fn heading_before_list_is_kept() {
        let nav = format!("
            <h1>Contents</h1>
            <ol>
                <li>{A}</li>
            </ol>
        ");

        assert_fixes(&nav, &nav);
    }


    #[test]
    fn nested_list_is_flattened() {
        let nav = format!("
            <ol>
                <li>{A}
                    <ol>
                        <li>{B}</li>
                    </ol>
                </li>
            </ol>");
        let fixed = format!("
            <ol>
                <li>{A}</li>
                <li>{B}</li>
            </ol>");

        assert_fixes(&nav, &fixed);
    }

    #[test]
    fn href_fragments_are_removed() {
        assert_fixes(
            &format!(r#"
                <ol>
                    <li><a href="a.xhtml#section">A</a></li>
                    <li>{B}</li>
                </ol>"#),
            &format!("
                <ol>
                    <li>{A}</li>
                    <li>{B}</li>
                </ol>"),
        );
    }

    #[test]
    fn multiple_navs_are_merged() {
        assert_fixes(
            &format!(r#"
                <ol>
                    <li>{A}</li>
                </ol>
            </nav>
            <nav epub:type="toc">
                <ol>
                    <li>{B}</li>
                </ol>"#),
            &format!("
                <ol>
                    <li>{A}</li>
                    <li>{B}</li>
                </ol>"),
        );
    }

    #[test]
    fn wrappers_are_flattened() {
        assert_fixes(
            &format!("
                <ol>
                    <li>
                        <div>{A}</div>
                    </li>
                    <div>
                        <li>{B}</li>
                    </div>
                </ol>"),
            &format!("<ol>
                <li>{A}</li>
                <li>{B}</li>
            </ol>"),
        );
    }

    #[test]
    fn empty_nested_list_is_removed() {
        assert_fixes(
            &format!("<ol>
                <li>{A}
                    <ol></ol>
                </li>
            </ol>"),
            &format!("<ol>
                <li>{A}</li>
            </ol>"),
        );
    }

    #[test]
    fn span_heading_links_to_first_child() {
        assert_fixes(
            &format!("<ol>
            <li>
                <span>Part</span>
                <ol>
                    <li>{B}</li>
                </ol>
            </li>
        </ol>"),
            &format!(r#"<ol>
                <li>{B}</li>
            </ol>"#),
        );
    }
}