//! What a parser leaves out of markup that is another program's: Blink's `kDisallowScriptingAndPluginContent`, by which what a person pastes brings
//! no code. A script element is read and is not in the tree, an `object`, an `embed` and an `applet` are not there but what stands in them is, and
//! an attribute that could run a script is left out (Element::StripScriptingAttributes).

use renderer_dom::attributes::is_address;
use renderer_dom::{Attributes, QName, Space};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_js::store::{Name, Store};
use renderer_js::text;

/// `ProtocolIsJavaScript`: the URL parser goes past what stands before an address and past the ends of lines in it.
fn runs(address: &str) -> bool {
    const SCHEME: &str = "javascript:";
    let rest = address.trim_start_matches(|c: char| c <= ' ');
    let units = rest.chars().filter(|c| !matches!(c, '\t' | '\n' | '\r'));
    let mut units = units.map(|c| c.to_ascii_lowercase());
    SCHEME.chars().all(|c| units.next() == Some(c))
}

/// Element::IsScriptingAttribute, with what the kinds of elements say of theirs.
fn is_scripting(store: &Store, element: QName, name: QName, value: &str) -> bool {
    let local = store.text(name.local()).to_string();
    let of = store.text(element.local()).to_string();
    let is_plain = name == QName::plain(name.local());
    if is_plain && local.starts_with("on") {
        return true;
    }
    match element.space() {
        Space::Html => {
            let is_document = matches!(&of[..], "iframe" | "frame") && local == "srcdoc";
            is_plain && (is_document || is_address(&of, &local) && runs(value))
        }
        Space::Svg => match &of[..] {
            "a" => local == "href" && runs(value),
            "animate" | "set" | "animateTransform" => match &local[..] {
                "from" | "to" => runs(value),
                "values" => value.split(';').any(runs),
                _ => false,
            },
            _ => false,
        },
        // Chrome 159 knows no link in MathML, and leaves this one.
        Space::MathMl => local == "href" && runs(value),
        _ => false,
    }
}

/// The attributes of a new element of this name without those that could run a script.
pub fn without_scripts(
    store: &Store,
    mem: &mut Mem,
    element: QName,
    attributes: Ref<Attributes>,
    shared: bool,
) -> Ref<Attributes> {
    let is_kept = |(name, value): &(QName, Value)| {
        let value = text::whole(store, mem, *value).to_string();
        !is_scripting(store, element, *name, &value)
    };
    let all: Vec<(QName, Value)> = Attributes::all(mem, attributes).collect();
    let kept: Vec<Value> = all
        .iter()
        .filter(|of| is_kept(of))
        .flat_map(|(name, value)| [name.value(), *value])
        .collect();
    match kept.len() == all.len() * 2 {
        true => attributes,
        false => Attributes::of(mem, &kept, *List::<Value>::default(), shared),
    }
}

/// Whether a start tag of HTML makes nothing: what holds the content of a plugin.
pub fn is_plugin(tag: Name) -> bool {
    matches!(tag, Name::OBJECT | Name::EMBED | Name::APPLET)
}

/// Whether the element is made and is nowhere.
pub fn is_script(name: QName) -> bool {
    name == QName::html(Name::SCRIPT) || name == QName::svg(Name::SCRIPT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_runs_however_it_is_written() {
        for of in [
            "javascript:x()",
            " \u{1}JavaScript:",
            "java\nscr\tipt:x",
            "\u{0}javascript:x",
        ] {
            assert!(runs(of), "{of:?}");
        }
        for of in [
            "",
            "javascript",
            "/javascript:x",
            "java script:x",
            "x",
            "\u{a0}javascript:x",
        ] {
            assert!(!runs(of), "{of:?}");
        }
    }
}
