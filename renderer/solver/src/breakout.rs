//! Markup that runs a program wherever it goes: what ends the place it stands in, and an element that runs one.
//!
//! The place comes from the parser that read the page's own text up to there. Whether the program runs is no fact of the text:
//! every proposal is fired by running the page.

use renderer_base::Text;
use renderer_html::Place;
use renderer_js::store::{Name, Store};
use renderer_page::Behind;

/// Elements whose text only their own end tag ends: HTML §13.2.6.4.4 and after, where the tokenizer leaves the data state.
const TEXTS: [&str; 9] = [
    "title", "textarea", "style", "xmp", "iframe", "noembed", "noframes", "noscript", "script",
];

/// The address of an image that no browser asks a server for: it has a scheme that is none.
pub const NOTHING: &str = "x:";

/// What goes into the markup, the likeliest first. `program` has no white space, quote or `>` in it. `scripts`: a script element
/// that the markup makes runs, as one that `document.write` wrote does and one that `innerHTML` made does not.
pub fn breakouts(store: &Store, place: Behind, program: &str, scripts: bool) -> Vec<Text> {
    let place = match place {
        Behind::Html(place) => place,
        Behind::Xml(place) => return of_xml(store, place, program),
    };
    let end_tag = |name: Name| format!("</{}>", store.text(name));
    let behind = |tag: Name| match store.text(tag).to_string() {
        name if TEXTS.contains(&&name[..]) => end_tag(tag),
        _ => String::new(),
    };
    let end = match place {
        Place::Markup => String::new(),
        Place::Text(name) => end_tag(name),
        Place::DoubleEscaped => "--></script>".to_owned(),
        Place::Plain => return Vec::new(),
        Place::Tag(tag) => format!(">{}", tag.map_or(String::new(), behind)),
        Place::Value { tag, quote, .. } => {
            let quote = quote.map_or(String::new(), |quote| char::from(quote).to_string());
            format!("{quote}>{}", behind(tag))
        }
        Place::Comment => "-->".to_owned(),
        Place::UpToTagEnd => ">".to_owned(),
        Place::CData => "]]>".to_owned(),
    };
    let script = scripts.then(|| format!("<script>{program}</script>"));
    let image = format!("<img src={NOTHING} onerror={program}>");
    let elements = script.into_iter().chain([image]);
    let whole = |element| Text::from(format!("{end}{element}").as_str());
    elements.map(whole).collect()
}

/// The same for XML, whose parser takes nothing of a text that is not well formed: what the text stood in begins again behind the element, so
/// that the page's own text ends it. In a tag that is none of an empty element that may be text as well, which leaves the tag its
/// namespaces. Each twice, for a place where the default namespace is not that of HTML.
fn of_xml(store: &Store, place: renderer_xml::Place, program: &str) -> Vec<Text> {
    use renderer_xml::Place;
    let name = |name: Name| store.text(name).to_string();
    let pair = |before: &str, behind: &str| [before.to_owned(), behind.to_owned()];
    let around = match place {
        Place::Markup => vec![pair("", "")],
        Place::Tag(Some(tag)) => vec![pair("/>", &format!("<{} ", name(tag))), pair(">", "")],
        Place::Value {
            tag,
            attribute,
            quote,
        } => {
            let again = format!("<{} {}={quote}", name(tag), name(attribute));
            vec![
                pair(&format!("{quote}/>"), &again),
                pair(&format!("{quote}>"), ""),
            ]
        }
        Place::Comment => vec![pair("-->", "<!--")],
        Place::CData => vec![pair("]]>", "<![CDATA[")],
        Place::Instruction => vec![pair("?>", "<?x ")],
        Place::Tag(None) | Place::Elsewhere => Vec::new(),
    };
    let program = program.replace('&', "&amp;").replace('<', "&lt;");
    let spaces = ["", " xmlns='http://www.w3.org/1999/xhtml'"];
    let all = around
        .iter()
        .flat_map(|around| spaces.map(|space| (around, space)));
    all.map(|([before, behind], space)| {
        let element = format!("<img{space} src='{NOTHING}' onerror='{program}'/>");
        Text::from(format!("{before}{element}{behind}").as_str())
    })
    .collect()
}
