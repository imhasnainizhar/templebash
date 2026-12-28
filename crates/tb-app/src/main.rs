//! templebash. So far it only says which version it is.

fn main() {
    println!("templebash {}", env!("CARGO_PKG_VERSION"));
}
