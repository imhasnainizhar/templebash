//! templebash. So far it only says which version it is.

mod chrome;
mod keys;
mod tabs;
mod terminal;

fn main() {
    println!("templebash {}", env!("CARGO_PKG_VERSION"));
}
