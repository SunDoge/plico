//! Minimal link probe: the executable references only SAVE, not every Lucide icon.
use plico_example_icons as icons;
fn main() {
    println!("{}", icons::SAVE.source());
}
