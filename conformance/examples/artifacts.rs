//! Locate the exact consumer artifacts compiled by Cargo.
fn main() {
    println!("{}", env!("OUT_DIR"));
}
