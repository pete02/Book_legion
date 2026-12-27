
#[cfg(test)]
mod extract_metadata{
    use super::*;
    use crate::verifier::{helpers::test_helpers, library::{ Field, extract_metadata}};


    // in test_helpers
    fn opf_with_metadata(fields: &[(&str, &str)]) -> String {
        let metadata: String = fields
            .iter()
            .map(|&(field, value)| {
                if value !=""{
                    format!("<{field}>{value}</{field}>")
                }else{
                    format!("<{field}/>")
                }
            })
            .collect();
        test_helpers::create_xml(&format!(
            r#"<package xmlns="http://www.idpf.org/2007/opf" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:opf="http://www.idpf.org/2007/opf">
                <metadata>{metadata}</metadata>
            </package>"#
        ))
    }
    #[track_caller]
    fn check(input: &[(&str, &str)], field: Field, expected: Option<&str>) {
        let opf = opf_with_metadata(input);
        let res = extract_metadata(&opf).expect("dc:extraction failed");

        assert_eq!(res.get(field), expected, "Got: {res:?}");
        assert_eq!(res.missing().contains(&field), expected.is_none(), "Got: {res:?}");
    }



    #[test]
    fn empty_opf_returns_error(){
        assert!(extract_metadata("dc:").is_err())
    }

    #[test]
    fn opf_without_metadata_returns_error(){
        let opf=test_helpers::create_xml(r#"
        <package>
            <manifest/>
            <spine/>
        </package>
        "#);

        assert!(extract_metadata(&opf).is_err())
    }


    #[test]
    fn empty_metadata_returns_missing(){
        let opf=test_helpers::create_xml(r#"
        <package>
            <metadata/>s
            <manifest/>
            <spine/>
        </package>
        "#);
        let res=extract_metadata(&opf);
        assert!(res.is_ok(), "Error:{}",res.unwrap_err());
        let extracted=res.unwrap();

        assert!(!extracted.missing().is_empty());
    }



    #[test]
    fn metadata_without_declared_dc_creates_error(){
        let opf=test_helpers::create_xml(r#"
            <package>
                <metadata>
                    <dc:title>test</dc:title>
                </metadata>
            </package>
        "#);

        let res=extract_metadata(&opf);
        assert!(res.is_err());
    }


    #[test]
    fn title_metadata_behaves_as_expected(){
        check(&[("dc:title","test")], Field::Title, Some("test"));
        check(&[("dc:title","test1"),("dc:title","test2")], Field::Title, Some("test1"));
        check(&[("dc:title", "")], Field::Title, None);
        check(&[], Field::Title, None);
    }

    #[test]
    fn author_metadata_behaves_as_expected(){
        check(&[], Field::Author, None);
        check(&[("dc:creator","test")], Field::Author, Some("test"));
        check(&[("dc:creator","test1"),("dc:creator","test2")], Field::Author, Some("test1, test2"));
    }

    #[test]
    fn identifier_metadata_behaves_as_expected(){
        check(&[], Field::Identifier, None);
        check(&[("dc:identifier","test")], Field::Identifier, Some("test"));
        check(&[("dc:identifier","test1"),("dc:identifier","test2")], Field::Identifier, Some("test1"));
    }

    #[test]
    fn subjects_metadata_behaves_as_expected(){
        check(&[], Field::Subject, None);
        check(&[("dc:subject","test")], Field::Subject, Some("test"));
        check(&[("dc:subject","test1"),("dc:subject","test2")], Field::Subject, Some("test1, test2"));
    }

    #[test]
    fn description_metadata_behaves_as_expected(){
        check(&[], Field::Description, None);
        check(&[("dc:description","test")], Field::Description, Some("test"));
        check(&[("dc:description","test1"),("dc:description","test2")], Field::Description, Some("test1, test2"));
    }


    #[test]
    fn series_metadata_behaves_as_expected(){
        check(&[], Field::Series, None);
        check(&[(r#"opf:meta name="calibre:series" content="Parasol Protectorate""#,"")], Field::Series, Some("Parasol Protectorate"));
        check(&[(r#"opf:meta name="calibre:series" content="Parasol Protectorate""#,""), (r#"opf:meta name="calibre:series" content="Test""#,"")], Field::Series, Some("Parasol Protectorate"));
    }

    #[test]
    fn series_index_metadata_behaves_as_expected(){
        check(&[], Field::Index, None);
        check(&[(r#"opf:meta name="calibre:series_index" content="3.0""#,"")], Field::Index, Some("3.0"));
        check(&[(r#"opf:meta name="calibre:series_index" content="3.0""#,""), (r#"opf:meta name="calibre:series_index" content="4.0""#,"")], Field::Index, Some("3.0"));
    }


    #[test]
    fn correct_opf_does_not_have_any_missing_fields(){
        let res=extract_metadata(CORRECT_OPF).expect("Should have meen ok");
        assert!(res.missing().is_empty(), "Missing: {:?}",res.missing())
    }

}

#[cfg(test)]
const CORRECT_OPF:&str=r#"<?xml version="1.0"  encoding="UTF-8"?>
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


#[cfg(test)]
mod metadata_tests{
    use crate::verifier::library::{Extraction, Field, Metadata};
    fn create_extraction(fields: &[(Field, &str)]) -> Extraction {
        let mut extraction = Extraction::default();

        for (field, value) in fields {
            extraction.values.insert(*field, value.to_string());
        }

        extraction
    }

    #[test]
    fn generate_metadata_with_all_fields() {
        let extraction = create_extraction(&[
            (Field::Title, "Test Book"),
            (Field::Author, "Test Author"),
            (Field::Identifier, "123456"),
            (Field::Series, "Test Series"),
            (Field::Index, "2"),
            (Field::Description, "Test Description"),
            (Field::Subject, "test Subject")
        ]);

        let metadata = Metadata::generate_metadata(extraction).unwrap();

        assert_eq!(metadata.title, "Test Book");
        assert_eq!(metadata.author, "Test Author");
        assert_eq!(metadata.identifier, "123456");
        assert_eq!(metadata.series, "Test Series");
        assert_eq!(metadata.series_index, "2");
        assert_eq!(metadata.description, "Test Description");
        assert_eq!(metadata.subject, "test Subject");

        assert_eq!(metadata.file_hash, "");
        assert_eq!(metadata.chapter_count, "");
        assert_eq!(metadata.profile_version, "v1");
        assert_eq!(metadata.opf_path, "");
    }

    #[test]
    fn generate_metadata_without_optional_fields() {
        let extraction = create_extraction(&[
            (Field::Title, "Test Book"),
            (Field::Author, "Test Author"),
            (Field::Identifier, "123456"),
            (Field::Description, "Test Description"),
            (Field::Subject, "Test Subject")
        ]);

        let metadata = Metadata::generate_metadata(extraction).unwrap();

        assert_eq!(metadata.title, "Test Book");
        assert_eq!(metadata.author, "Test Author");
        assert_eq!(metadata.identifier, "123456");
        assert_eq!(metadata.series, "");
        assert_eq!(metadata.series_index, "");
        assert_eq!(metadata.description, "Test Description");
        assert_eq!(metadata.subject, "Test Subject");
    }

    #[test]
    fn generate_metadata_fails_without_title() {
        let extraction = create_extraction(&[
            (Field::Author, "Test Author"),
            (Field::Identifier, "123456"),
        ]);

        assert!(Metadata::generate_metadata(extraction).is_err());
    }

    #[test]
    fn generate_metadata_fails_without_author() {
        let extraction = create_extraction(&[
            (Field::Title, "Test Book"),
            (Field::Identifier, "123456"),
        ]);

        assert!(Metadata::generate_metadata(extraction).is_err());
    }

    #[test]
    fn generate_metadata_fails_without_identifier() {
        let extraction = create_extraction(&[
            (Field::Title, "Test Book"),
            (Field::Author, "Test Author"),
        ]);

        assert!(Metadata::generate_metadata(extraction).is_err());
    }

    #[test]
    fn generate_metadata_fails_without_description() {
        let extraction = create_extraction(&[
            (Field::Title, "Test Book"),
            (Field::Author, "Test Author"),
            (Field::Identifier, "123456"),
        ]);

        assert!(Metadata::generate_metadata(extraction).is_err());
    }

    #[test]
    fn generate_metadata_fails_when_all_required_fields_are_missing() {
        let extraction = Extraction::default();

        assert!(Metadata::generate_metadata(extraction).is_err());
    }
}