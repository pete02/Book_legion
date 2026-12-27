#[cfg(test)]

mod tests{

    use crate::verifier::{helpers::test_helpers::make_zip, package::validate_container};

    fn create_root_file(path: &str) -> Vec<u8> {
        format!(r#"<?xml version="1.0"?>
    <container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
    <rootfiles>
        <rootfile full-path="{path}"  media-type="application/oebps-package+xml"/>
    </rootfiles>
    </container>"#)
        .into_bytes()
    }

    fn create_two_root_files(path1: &str, path2:&str) -> Vec<u8> {
        format!(r#"<?xml version="1.0"?>
    <container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
    <rootfiles>
        <rootfile full-path="{path1}"  media-type="application/oebps-package+xml"/>
        <rootfile full-path="{path2}"  media-type="application/oebps-package+xml"/>
    </rootfiles>
    </container>"#)
        .into_bytes()
    }

    mod package {
        use crate::verifier::package::validate_package; 
        use super::*;

        #[test]
        fn empty_zip_causes_an_error(){
            let mut zip=make_zip(&[]);
            assert!(validate_package(&mut zip).is_err());
        }

        #[test]
        fn zip_with_missing_container_xml_causes_an_error(){
            let mut zip= make_zip(&[("package.opf", PROPER.as_bytes())]);
            assert!(validate_package(&mut zip).is_err())
        }

        #[test]
        fn zip_with_missing_opf_causes_an_error(){
            let mut zip=make_zip(&[("META-INF/container.xml",&create_root_file("good.opf"))]);
            assert!(validate_package(&mut zip).is_err())
        }
        #[test]
        fn propre_zip_returns_both_correct_path_and_text(){
            let mut zip=make_zip(&[("META-INF/container.xml",&create_root_file("good.opf")),("good.opf", PROPER.as_bytes())]);
            let res=validate_package(&mut zip);
            assert!(res.is_ok());
            let opf=res.unwrap();
            assert_eq!(opf.path, "good.opf");
            assert_eq!(opf.text, PROPER);
        }
    }


    mod container{
        use super::*;

        #[test]
        fn empty_zip_returns_error(){
            let mut zip=make_zip(&[]);
            assert!(validate_container(&mut zip).is_err())
        }

        #[test]
        fn zip_without_container_file_returns_error(){
            let mut zip=make_zip(&[("test", b"test")]);
            assert!(validate_container(&mut zip).is_err())
        }  

        #[test]
        fn zip_with_empty_path_type_returns_error(){
            let mut zip=make_zip(&[("META-INF/container.xml", b"test")]);
            assert!(validate_container(&mut zip).is_err())
        }

        #[test]
        fn empty_path_returns_error(){
            let mut zip=make_zip(&[("META-INF/container.xml", &create_root_file(""))]);
            assert!(validate_container(&mut zip).is_err())
        }


        #[test]
        fn good_path_returns_ok(){
            let mut zip=make_zip(&[("META-INF/container.xml", &create_root_file("good.opf"))]);
            let path=validate_container(&mut zip);
            assert!(path.is_ok(),"error: {}", path.unwrap_err());
            assert_eq!(path.unwrap(), "good.opf")
        }


        #[test]
        fn escaping_path_returns_error(){
            let mut zip=make_zip(&[("META-INF/container.xml", &create_root_file("../bad.opf"))]);
            let path=validate_container(&mut zip);
            assert!(path.is_err(),"error, found path: {}", path.unwrap ());
        }

            #[test]
        fn multiple_root_files_causes_an_errors(){
            let mut zip=make_zip(&[("META-INF/container.xml", &create_two_root_files("good.opf", "2bad.opf"))]);
            let path=validate_container(&mut zip);
            assert!(path.is_err())
        }

    } 




    mod opf{
        use crate::verifier::{helpers::test_helpers::make_zip, package::validate_opf};
        use super::*;

        #[test]
        fn zip_without_opf_is_rejected(){
            let mut zip=make_zip(&[]);
            assert!(validate_opf(&mut zip, "").is_err());
        }

        #[test]
        fn malformed_opf_is_rejected(){
            let mut zip=make_zip(&[("package.opf", b"test")]);
            assert!(validate_opf(&mut zip, "package.opf").is_err())
        }

        #[test]
        fn well_formed_opf_without_package_is_rejected(){
            let opf=r#"<?xml version="1.0"  encoding="UTF-8"?>
                <test></test>
            "#;

            let mut zip=make_zip(&[("package.opf", opf.as_bytes())]);
            let res=validate_opf(&mut zip, "package.opf");
            assert!(res.is_err(), "error: {}", res.unwrap_err())
        }

        #[test]
        fn wellformed_opf_without_manifest_is_rejected(){
            let opf=r#"<?xml version="1.0"  encoding="UTF-8"?>
                <package>
                <spine>
                </spine>
                </package>
            "#;

            let mut zip=make_zip(&[("package.opf", opf.as_bytes())]);
            let res=validate_opf(&mut zip, "package.opf");
            assert!(res.is_err(),"error: {}", res.unwrap_err()) 
        }

        #[test]
        fn wellformed_opf_without_spine_is_rejected(){
            let opf=r#"<?xml version="1.0"  encoding="UTF-8"?>
                <package>
                <manifest>
                </manifest>
                </package>
            "#;

            let mut zip=make_zip(&[("package.opf", opf.as_bytes())]);
            assert!(validate_opf(&mut zip, "package.opf").is_err())    
        }

        #[test]
        fn wellformed_opf_with_empty_manifest_and_spine_are_accepted(){
            let opf=r#"<?xml version="1.0"  encoding="UTF-8"?>
                <package>
                <manifest>
                </manifest>
                <spine>
                </spine> 
                </package>
            "#;

            let mut zip=make_zip(&[("package.opf", opf.as_bytes())]);
            let result=validate_opf(&mut zip, "package.opf");
            assert!(result.is_ok(), "error: {}",result.unwrap_err());
            assert_eq!(result.unwrap(), opf);    
        }

        #[test]
        fn wellformed_test_opf_is_not_changed(){
            let mut zip=make_zip(&[("package.opf", PROPER.as_bytes())]);
            let result=validate_opf(&mut zip, "package.opf");
            assert!(result.is_ok());
            assert_eq!(result.unwrap(), PROPER)
        }
    }


    fn gen_xml(text:&str)->String{
        format!(r#"<?xml version="1.0"  encoding="UTF-8"?>{}"#,text)
    }

    mod deduplicator{
        use xmltree::Element;

        use crate::verifier::package::{merge_children, tests::tests::gen_xml};

        #[test]
        fn single_element_is_kept(){
            let test=gen_xml(r#"
            <test></test>
            "#);

            let mut element=Element::parse(test.as_bytes()).unwrap();
            let original=element.clone();

            merge_children(&mut element, "test");
            assert_eq!(element, original)
        }
        #[test]
        fn child_is_kept(){
            let test=gen_xml(r#"
            <test>
                <child></child>
            </test>
            "#);

            let mut element=Element::parse(test.as_bytes()).unwrap();
            let original=element.clone();

            merge_children(&mut element, "test");
            assert_eq!(element, original)
        }
        #[test]
        fn children_are_merged() {
            let test = gen_xml(r#"
            <root>
                <test>
                    <child1>test</child1>
                </test>
                <test>
                    <child2>test</child2>
                </test>
            </root>
            "#);

            let correct = gen_xml(r#"
            <root>
                <test>
                    <child1>test</child1>
                    <child2>test</child2>
                </test>
            </root>
            "#);

            let mut element = Element::parse(test.as_bytes()).unwrap();
            let expected = Element::parse(correct.as_bytes()).unwrap();

            merge_children(&mut element, "test");
            assert_eq!(element, expected);
        }
    }


    const PROPER: &str=r#"<?xml version="1.0"  encoding="UTF-8"?>
    <package xmlns="http://www.idpf.org/2007/opf" version="2.0" unique-identifier="uuid_id">
    <metadata xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xmlns:opf="http://www.idpf.org/2007/opf" xmlns:dcterms="http://purl.org/dc/terms/" xmlns:calibre="http://calibre.kovidgoyal.net/2009/metadata" xmlns:dc="http://purl.org/dc/elements/1.1/">
        <dc:creator opf:role="aut" opf:file-as="Carriger, Gail">Gail Carriger</dc:creator>
    <dc:publisher>Orbit</dc:publisher>
        <meta name="calibre:series_index" content="3.0"/>
        <dc:description>&lt;h3&gt;Product Description&lt;/h3&gt;&lt;p&gt;Quitting her husband's house and moving back in with her horrible family, Lady Maccon becomes the scandal of the London season.  &lt;/p&gt;&lt;p&gt;Queen Victoria dismisses her from the Shadow Council, and the only person who can explain anything, Lord Akeldama, unexpectedly leaves town. To top it all off, Alexia is attacked by homicidal mechanical ladybugs, indicating, as only ladybugs can, the fact that all of London's vampires are now very much interested in seeing Alexia quite thoroughly dead.  &lt;/p&gt;&lt;p&gt;While Lord Maccon elects to get progressively more inebriated and Professor Lyall desperately tries to hold the Woolsey werewolf pack together, Alexia flees England for Italy in search of the mysterious Templars. Only they know enough about the preternatural to explain her increasingly inconvenient condition, but they may be worse than the vampires -- and they're armed with pesto. &lt;/p&gt;&lt;h3&gt;About the Author&lt;/h3&gt;&lt;p&gt;Ms. Carriger began writing in order to cope with being raised in obscurity by an expatriate Brit and an incurable curmudgeon. She escaped small town life and inadvertently acquired several degrees in Higher Learning. Ms. Carriger then traveled the historic cities of Europe, subsisting entirely on biscuits secreted in her handbag. She now resides in the Colonies, surrounded by a harem of Armenian lovers, where she insists on tea imported directly from London and cats that pee into toilets. She is fond of teeny tiny hats and tropical fruit. Find out more about the author at www.gailcarriger.com. &lt;/p&gt;</dc:description>
        <dc:language>en</dc:language>
        <meta name="calibre:timestamp" content="2010-11-26T01:26:35.593000+00:00"/>
        <dc:title>Blameless</dc:title>
        <meta name="cover" content="cover"/>
        <dc:date>2010-09-15T07:00:00+00:00</dc:date>
        <dc:contributor opf:role="bkp">calibre (0.7.34) [http://calibre-ebook.com]</dc:contributor>
        <dc:identifier opf:scheme="ISBN">9780316074155</dc:identifier>
        <dc:identifier id="uuid_id" opf:scheme="uuid">ed62ce6b-852a-416b-af11-0dd08017dd53</dc:identifier>
        <opf:meta name="calibre:series" content="Parasol Protectorate"/>
    <opf:meta name="calibre:rating" content="8"/>
    <dc:subject>General</dc:subject>
    <dc:subject>Fiction</dc:subject>
    <dc:subject>Fantasy</dc:subject>
    <dc:subject>Fantasy fiction</dc:subject>
    <dc:subject>Horror</dc:subject>
    <dc:subject>Horror - General</dc:subject>
    <dc:subject>Fantasy - General</dc:subject>
    <dc:subject>Vampires</dc:subject>
    <dc:subject>Historical</dc:subject>
    <dc:subject>Horror fiction</dc:subject>
    <dc:subject>Fiction - Fantasy</dc:subject>
    <dc:subject>Science Fiction And Fantasy</dc:subject>
    <dc:subject>Romance</dc:subject>
    <dc:subject>Occult &amp; Supernatural</dc:subject>
    <dc:subject>Fiction - Romance</dc:subject>
    <dc:subject>Romance - Paranormal</dc:subject>
    <dc:subject>Paranormal</dc:subject>
    <dc:subject>Werewolves</dc:subject>
    <dc:subject>Italy</dc:subject>
    <dc:subject>Fantasy - Historical</dc:subject>
    <dc:subject>London (England) - History - 1800-1950</dc:subject>
    <dc:subject>Tarabotti; Alexia (Fictitious character)</dc:subject>
    </metadata>
    <manifest>
        <item href="Blameless_split_000.html" id="id142" media-type="application/xhtml+xml"/>
        <item href="Blameless_split_001.html" id="id141" media-type="application/xhtml+xml"/>
        <item href="Blameless_split_002.html" id="id140" media-type="application/xhtml+xml"/>
        <item href="Blameless_split_003.html" id="id139" media-type="application/xhtml+xml"/>
        <item href="Blameless_split_004.html" id="id138" media-type="application/xhtml+xml"/>
        <item href="Blameless_split_005.html" id="id137" media-type="application/xhtml+xml"/>
        <item href="Blameless_split_006.html" id="id136" media-type="application/xhtml+xml"/>
        <item href="Blameless_split_007.html" id="id135" media-type="application/xhtml+xml"/>
        <item href="Blameless_split_008.html" id="id134" media-type="application/xhtml+xml"/>
        <item href="Blameless_split_009.html" id="id133" media-type="application/xhtml+xml"/>
        <item href="Blameless_split_010.html" id="id132" media-type="application/xhtml+xml"/>
        <item href="Blameless_split_011.html" id="id131" media-type="application/xhtml+xml"/>
        <item href="Blameless_split_012.html" id="id130" media-type="application/xhtml+xml"/>
        <item href="Blameless_split_013.html" id="id129" media-type="application/xhtml+xml"/>
        <item href="Blameless_split_014.html" id="id128" media-type="application/xhtml+xml"/>
        <item href="Blameless_split_015.html" id="id127" media-type="application/xhtml+xml"/>
        <item href="Blameless_split_016.html" id="id126" media-type="application/xhtml+xml"/>
        <item href="Blameless_split_017.html" id="id125" media-type="application/xhtml+xml"/>
        <item href="Blameless_split_018.html" id="id124" media-type="application/xhtml+xml"/>
        <item href="Blameless_split_019.html" id="id123" media-type="application/xhtml+xml"/>
        <item href="Blameless_split_020.html" id="id122" media-type="application/xhtml+xml"/>
        <item href="Blameless_split_021.html" id="id121" media-type="application/xhtml+xml"/>
        <item href="Blameless_split_022.html" id="id120" media-type="application/xhtml+xml"/>
        <item href="Blameless_split_023.html" id="id119" media-type="application/xhtml+xml"/>
        <item href="Blameless_split_024.html" id="id118" media-type="application/xhtml+xml"/>
        <item href="Blameless_split_025.html" id="id117" media-type="application/xhtml+xml"/>
        <item href="Blameless_split_026.html" id="id116" media-type="application/xhtml+xml"/>
        <item href="Blameless_split_027.html" id="id115" media-type="application/xhtml+xml"/>
        <item href="Blameless_split_028.html" id="id114" media-type="application/xhtml+xml"/>
        <item href="Blameless_split_029.html" id="id113" media-type="application/xhtml+xml"/>
        <item href="Blameless_split_030.html" id="id112" media-type="application/xhtml+xml"/>
        <item href="Blameless_split_031.html" id="id111" media-type="application/xhtml+xml"/>
        <item href="Blameless_split_032.html" id="id110" media-type="application/xhtml+xml"/>
        <item href="Blameless_split_033.html" id="id19" media-type="application/xhtml+xml"/>
        <item href="Blameless_split_034.html" id="id18" media-type="application/xhtml+xml"/>
        <item href="Blameless_split_035.html" id="id17" media-type="application/xhtml+xml"/>
        <item href="Blameless_split_036.html" id="id16" media-type="application/xhtml+xml"/>
        <item href="Blameless_split_037.html" id="id15" media-type="application/xhtml+xml"/>
        <item href="Blameless_split_038.html" id="id14" media-type="application/xhtml+xml"/>
        <item href="Blameless_split_039.html" id="id13" media-type="application/xhtml+xml"/>
        <item href="Blameless_split_040.html" id="id12" media-type="application/xhtml+xml"/>
        <item href="Blameless_split_041.html" id="id11" media-type="application/xhtml+xml"/>
        <item href="cover.jpeg" id="cover" media-type="image/jpeg"/>
        <item href="images/00002.jpg" id="id4" media-type="image/jpeg"/>
        <item href="images/00003.jpg" id="id5" media-type="image/jpeg"/>
        <item href="stylesheet.css" id="css" media-type="text/css"/>
        <item href="titlepage.xhtml" id="titlepage" media-type="application/xhtml+xml"/>
        <item href="toc.ncx" media-type="application/x-dtbncx+xml" id="ncx"/>
    </manifest>
    <spine toc="ncx">
        <itemref idref="titlepage"/>
        <itemref idref="id142"/>
        <itemref idref="id141"/>
        <itemref idref="id140"/>
        <itemref idref="id139"/>
        <itemref idref="id138"/>
        <itemref idref="id137"/>
        <itemref idref="id136"/>
        <itemref idref="id135"/>
        <itemref idref="id134"/>
        <itemref idref="id133"/>
        <itemref idref="id132"/>
        <itemref idref="id131"/>
        <itemref idref="id130"/>
        <itemref idref="id129"/>
        <itemref idref="id128"/>
        <itemref idref="id127"/>
        <itemref idref="id126"/>
        <itemref idref="id125"/>
        <itemref idref="id124"/>
        <itemref idref="id123"/>
        <itemref idref="id122"/>
        <itemref idref="id121"/>
        <itemref idref="id120"/>
        <itemref idref="id119"/>
        <itemref idref="id118"/>
        <itemref idref="id117"/>
        <itemref idref="id116"/>
        <itemref idref="id115"/>
        <itemref idref="id114"/>
        <itemref idref="id113"/>
        <itemref idref="id112"/>
        <itemref idref="id111"/>
        <itemref idref="id110"/>
        <itemref idref="id19"/>
        <itemref idref="id18"/>
        <itemref idref="id17"/>
        <itemref idref="id16"/>
        <itemref idref="id15"/>
        <itemref idref="id14"/>
        <itemref idref="id13"/>
        <itemref idref="id12"/>
        <itemref idref="id11"/>
    </spine>
    <guide>
        <reference href="Blameless_split_041.html#filepos724159" type="toc" title="Table of Contents"/>
        <reference href="titlepage.xhtml" type="cover" title="Cover"/>
    </guide>
    </package>
    "#;
}