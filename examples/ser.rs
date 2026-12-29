use foren_core::html;
fn main() {
    let path = std::env::args().nth(1).unwrap();
    let s = std::fs::read_to_string(path).unwrap();
    let doc = html::parse(&s);
    print!("{}", html::serialize_document(&doc));
}
