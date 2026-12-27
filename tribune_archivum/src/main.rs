#![warn(clippy::cognitive_complexity)]
mod verifier;

fn main() {
    let _=verifier::verify_epub("test");
}
