use crate::nav::verify::verify;



#[test]
fn empty_string_returns_error(){
    assert!(verify("").is_err())
}

#[test]
fn malformed_string_returns_error(){
    assert!(verify("asdasd").is_err())
}

#[test]
fn minimal_nav_is_ok(){
    let nav=r#"
        
    "#;
}