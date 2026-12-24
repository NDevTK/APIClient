//! Prints what the table says of the names that begin so: `look <locale> <beginning>…`.
use renderer_locale::data::Locale;
fn main() {
    let mut args = std::env::args().skip(1);
    let tag = args.next().expect("a locale");
    let locale = Locale::of(&tag).expect("a locale of the table");
    for begin in args {
        for named in locale.all(&begin) {
            println!("{begin}{}\t{}", named.name, named.text);
        }
    }
}
