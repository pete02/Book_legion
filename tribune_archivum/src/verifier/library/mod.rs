use std::error::Error;

use xmltree::{Element};

mod tests;

use std::collections::HashMap;
use strum::{AsRefStr, EnumIter, IntoEnumIterator};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, EnumIter, AsRefStr)]
pub enum Field {
    #[strum(serialize = "title")]
    Title,
    #[strum(serialize = "creator")]
    Author,
    #[strum(serialize= "identifier")]
    Identifier,
    #[strum(serialize = "subject")]
    Subject,
    #[strum(serialize = "series")]
    Series,
    #[strum(serialize = "description")]
    Description,
    #[strum(serialize = "index")]
    Index
}

#[derive(Debug, Default)]
pub struct Extraction {
    values: HashMap<Field, String>,
}

impl Extraction {
    pub fn get(&self, field: Field) -> Option<&str> {
        self.values.get(&field).map(String::as_str)
    }

    pub fn missing(&self) -> Vec<Field> {
        Field::iter()
            .filter(|field| !self.values.contains_key(field) )
            .collect()
    }
}


const FIRSTS:[&str; 2]=[
    "title",
    "identifier"
];



pub struct Metadata{
    title: String,
    author: String,
    identifier: String,
    series: String,
    series_index: String,
    description: String,
    file_hash: String,
    chapter_count: String,
    profile_version: String,
    opf_path:String
}

pub fn extract_metadata(opf: &str)->Result<Extraction, Box<dyn Error>>{
    let root= Element::parse(opf.as_bytes())?;
    let Some(metadata)=root.get_child("metadata") else{
        return Err("no metadata".into());
    };
    let mut extracted=Extraction::default();
    
    for field in Field::iter() {
        let list=extract_ns(metadata, field.as_ref());
        let op = if !FIRSTS.contains(&field.as_ref()){
            Some(&list.join(", "))
        }else{
            list.first()
        };

        if let Some(value)=op && !value.is_empty() {
            extracted.values.insert(field, value.to_owned());
        }
    }

    let series=extract_meta_element(metadata, "calibre:series");
    if let Some(head)=series.first(){
        extracted.values.insert(Field::Series, head.to_owned());
    }

    let index=extract_meta_element(metadata, "calibre:series_index");
    if let Some(head)=index.first(){
        extracted.values.insert(Field::Index, head.to_owned());
    }

    Ok(extracted)
}

fn extract_meta_element(element: &Element, name: &str)->Vec<String>{
    let children= element.children.iter()
        .map(|f|f.as_element())
        .filter_map(|f|f)
        .filter(|f|f.name == "meta");
        
    let texts:Vec<String>=children
        .filter(|f|f.attributes.get("name").is_some_and(|n|n==name))
        .filter_map(|f|f.attributes.get("content"))
        .map(|f|f.to_owned()).collect();

    texts


}

fn extract_ns(element: &Element, field: &str)->Vec<String>{
    let children= element.children.iter()
        .map(|f|f.as_element())
        .filter_map(|f|f);

    let texts=children
        .filter(|f|f.name==field)
        .filter_map(|f|f.get_text())
        .map(|text|text.into_owned())
        .collect();


    texts

}