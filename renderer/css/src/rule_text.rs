//! cssom-1 §6.4 "serialize a CSS rule": the text of a rule of a sheet that is read, as Chrome 159 writes it.
//!
//! Residual. Not covered: the values of descriptors, which are written token by token and not as the values that they are, and
//! `@font-feature-values`, whose blocks are left out. The next diff builds: their own values with the interfaces that give them. Absence shows as: a `cssText` that keeps `1.0` or `local(x)` as the sheet has it.

use crate::block::{Block, BlockReader, Of};
use crate::media::Media;
use crate::parser::Text;
use crate::selector::ListId;
use crate::serialize::{identifier, selectors, string};
use crate::sheet::{Place, RuleKind, Sheet};
use crate::token::{Kind, Source, Token};
use crate::tokenizer::Tokens;
use crate::unit::{Unit, is_space};
use renderer_base::Work;
use renderer_content::store::{Name, Store};
use std::task::Poll;

/// What a sheet says and the text that it was read from.
#[derive(Clone, Copy)]
pub struct Written<'a, U> {
    pub store: &'a Store,
    pub sheet: &'a Sheet,
    pub units: &'a [U],
    pub quirks: bool,
}

/// What is still to be written, the next last.
enum Item {
    Text(&'static str),
    Rule(u32),
}

/// css-cascade-5 §2 Importing Style Sheets: what `@import` says.
#[derive(Default, Debug)]
struct Import {
    address: Vec<u16>,
    /// The name of its layer, which is empty for one without.
    layer: Option<Vec<u16>>,
    /// The condition as it stands.
    supports: Option<Vec<u16>>,
    media: String,
}

fn put(text: &str, to: &mut Vec<u16>) {
    to.extend(text.encode_utf16());
}

/// Reads units by their tokens, in one piece.
pub(crate) fn tokenized<U: Unit, R>(units: &[U], read: impl FnOnce(Text<'_, U>) -> R) -> R {
    let mut tokens = Tokens::default();
    let done = tokens.step(units, &mut Work::new(u32::MAX));
    assert!(done, "a text of 2^32 units");
    read(Text {
        source: Source { units },
        tokens: &tokens.list,
    })
}

impl<U: Unit> Written<'_, U> {
    fn part(&self, place: &Place) -> &[U] {
        &self.units[place.start as usize..place.end as usize]
    }

    /// The units with one space where white space stands.
    fn collapsed(&self, place: &Place) -> Vec<u16> {
        let mut to: Vec<u16> = Vec::new();
        for unit in self.part(place) {
            match unit.unit() {
                unit if !is_space(unit) => to.push(unit),
                _ if to.last() != Some(&0x20) => to.push(0x20),
                _ => {}
            }
        }
        while to.last() == Some(&0x20) {
            to.pop();
        }
        to
    }

    /// The rules in another one, or those of the sheet itself, that the CSSOM has.
    pub fn kids(&self, of: Option<u32>) -> impl Iterator<Item = u32> {
        kids(self.sheet, of)
    }

    /// Where the declarations of a rule itself stand: those before the first rule in it.
    pub fn declared(&self, at: u32) -> Place {
        let rule = &self.sheet.rules[at as usize];
        let next = |at: u32| self.sheet.rules.get(at as usize);
        if matches!(
            rule.kind,
            RuleKind::NestedDeclarations(_)
                | RuleKind::PageDeclarations
                | RuleKind::FunctionDeclarations
        ) {
            // They end where the next rule of the block begins.
            let around = &self.sheet.rules[rule.around as usize];
            let end = next(rule.behind).filter(|_| rule.behind < around.behind);
            return rule.place.start..end.map_or(around.block.end, |next| next.place.start);
        }
        let first = next(at + 1).filter(|_| at + 1 < rule.behind);
        rule.block.start..first.map_or(rule.block.end, |first| first.place.start)
    }

    /// The declarations of a rule itself.
    pub fn block(&self, at: u32) -> Block {
        let mut reader = BlockReader::new(self.quirks);
        let units = self.part(&self.declared(at));
        let read = reader.step(units, self.store, &mut Work::new(u32::MAX));
        let Poll::Ready(mut block) = read else {
            panic!("a text of 2^32 units");
        };
        if matches!(self.sheet.rules[at as usize].kind, RuleKind::Keyframe(_)) {
            // css-animations-1 §3: of the animation it says only how the way to the next one goes.
            let is_kept = |of: Of| match of {
                Of::Property(property) => {
                    let of_all = property.name().strip_prefix("animation-");
                    of_all.is_none_or(|own| ["timing-function", "composition"].contains(&own))
                }
                Of::Custom(_) => true,
            };
            block
                .declarations
                .retain(|one| !one.important && is_kept(one.of));
        }
        block
    }

    pub fn selectors(&self, list: ListId) -> Vec<u16> {
        selectors(self.store, &self.sheet.selectors, list)
    }

    fn name(&self, name: Name, to: &mut Vec<u16>) {
        identifier(self.store.text(name).units(), to);
    }

    fn layer(&self, at: u32, to: &mut Vec<u16>) {
        for (i, part) in self.sheet.layers[at as usize].iter().enumerate() {
            put(if i > 0 { "." } else { "" }, to);
            self.name(*part, to);
        }
    }

    /// css-animations-1 §4.3 "keyText".
    fn offsets(&self, places: &Place) -> String {
        let places = &self.sheet.offsets[places.start as usize..places.end as usize];
        // Chrome 159 writes six digits.
        let number = |at: &f64| {
            let text = format!("{:.4}", *at * 100.0);
            text.trim_end_matches('0').trim_end_matches('.').to_owned() + "%"
        };
        places.iter().map(number).collect::<Vec<_>>().join(", ")
    }

    /// The word behind the `@` of the rule as it is written.
    fn word(&self, at: u32) -> String {
        let place = &self.sheet.rules[at as usize].place;
        let units = self.part(place)[1..].iter().map(|unit| unit.unit());
        let word = units.take_while(|unit| crate::unit::is_ident(*unit));
        String::from_utf16_lossy(&word.collect::<Vec<u16>>()).to_ascii_lowercase()
    }

    fn import(&self, place: &Place) -> Import {
        tokenized(self.part(place), |text| {
            let mut import = Import::default();
            let inside = |token: Token, at: u32| at + 1..token.link.min(text.end());
            let raw = |span: std::ops::Range<u32>| -> Vec<u16> {
                let [Some(first), Some(last)] = [span.start, span.end.wrapping_sub(1)]
                    .map(|at| text.get(at).filter(|_| !span.is_empty()))
                else {
                    return Vec::new();
                };
                let units = &text.source.units[first.start as usize..last.end as usize];
                units.iter().map(|unit| unit.unit()).collect()
            };
            let Some(first) = text.get(0) else {
                return import;
            };
            let address = if first.kind == Kind::Function {
                text.get(text.skip_spaces(1))
                    .filter(|t| t.kind == Kind::String)
            } else {
                Some(first)
            };
            import.address = address
                .map(|token| text.source.text(token))
                .unwrap_or_default();
            let mut at = text.skip_spaces(text.behind(0));
            while let Some(token) = text.get(at) {
                let is = |name: &str| text.source.is(token, name);
                match token.kind {
                    Kind::Ident if is("layer") && import.layer.is_none() => {
                        import.layer = Some(Vec::new());
                    }
                    Kind::Function if is("layer") && import.layer.is_none() => {
                        import.layer = Some(raw(text.trimmed(inside(token, at))));
                    }
                    Kind::Function if is("supports") && import.supports.is_none() => {
                        let inside = inside(token, at);
                        let start = text.skip_spaces(inside.start).min(inside.end);
                        import.supports = Some(raw(start..inside.end));
                    }
                    _ => break,
                }
                at = text.skip_spaces(text.behind(at));
            }
            import.media = Media::read(self.store, text, at.min(text.end())..text.end()).text();
            import
        })
    }

    /// css-namespaces-3 §2: the prefix of `@namespace`, empty for none, and the namespace.
    fn namespace(&self, at: u32) -> [Vec<u16>; 2] {
        tokenized(self.part(&self.sheet.rules[at as usize].place), |text| {
            let mut found = [Vec::new(), Vec::new()];
            for token in text.tokens.iter().skip(1) {
                match token.kind {
                    Kind::Ident => found[0] = text.source.name(*token),
                    Kind::String | Kind::Url => found[1] = text.source.text(*token),
                    _ => {}
                }
            }
            found
        })
    }

    /// css-conditional-3 §7.3 The CSSConditionRule interface: its `conditionText`.
    pub fn condition(&self, at: u32) -> Vec<u16> {
        let mut to = Vec::new();
        match &self.sheet.rules[at as usize].kind {
            RuleKind::Media(media) => put(&self.sheet.media[*media as usize].text(), &mut to),
            RuleKind::Supports(place, _) => to = self.collapsed(place),
            RuleKind::Container(queries) => {
                put(&self.sheet.containers[*queries as usize].text, &mut to);
            }
            other => unreachable!("{other:?} has no condition"),
        }
        to
    }

    /// css-conditional-5 §8.1 The CSSContainerRule interface: the name and the query of the one condition, or nothing where it has more.
    pub fn container(&self, at: u32) -> [Vec<u16>; 2] {
        let RuleKind::Container(queries) = self.sheet.rules[at as usize].kind else {
            unreachable!("it is of such a rule");
        };
        let [query] = &self.sheet.containers[queries as usize].all[..] else {
            return Default::default();
        };
        let mut all = [Vec::new(), Vec::new()];
        if let Some(name) = query.name {
            self.name(name, &mut all[0]);
        }
        put(query.text(), &mut all[1]);
        all
    }

    /// The text of a rule.
    pub fn rule(&self, at: u32) -> Vec<u16> {
        let mut to = Vec::new();
        let mut rest = vec![Item::Rule(at)];
        while let Some(item) = rest.pop() {
            match item {
                Item::Text(text) => put(text, &mut to),
                Item::Rule(at) => self.begin(at, &mut to, &mut rest),
            }
        }
        to
    }

    fn begin(&self, at: u32, to: &mut Vec<u16>, rest: &mut Vec<Item>) {
        let rule = &self.sheet.rules[at as usize];
        let kids: Vec<u32> = self.kids(Some(at)).collect();
        let mut grouped = |to: &mut Vec<u16>| {
            put(" {\n", to);
            rest.push(Item::Text("}"));
            for kid in kids.iter().rev() {
                rest.extend([Item::Text("\n"), Item::Rule(*kid), Item::Text("  ")]);
            }
        };
        match &rule.kind {
            RuleKind::Style(of) => {
                to.extend(self.selectors(*of));
                let declared = self.block(at).css_text(self.store);
                put(" {", to);
                if kids.is_empty() {
                    if !declared.is_empty() {
                        put(" ", to);
                        to.extend(declared);
                    }
                    return put(" }", to);
                }
                if !declared.is_empty() {
                    put("\n  ", to);
                    to.extend(declared);
                }
                rest.push(Item::Text("\n}"));
                for kid in kids.iter().rev() {
                    rest.extend([Item::Rule(*kid), Item::Text("\n  ")]);
                }
            }
            RuleKind::NestedDeclarations(_) => to.extend(self.block(at).css_text(self.store)),
            RuleKind::FunctionDeclarations => {
                to.extend(self.descriptors(at));
                to.pop();
            }
            RuleKind::Media(media) => {
                put("@media ", to);
                put(&self.sheet.media[*media as usize].text(), to);
                grouped(to);
            }
            RuleKind::Supports(place, _) => {
                put("@supports ", to);
                to.extend(self.collapsed(place));
                grouped(to);
            }
            RuleKind::Container(queries) => {
                put("@container ", to);
                put(&self.sheet.containers[*queries as usize].text, to);
                grouped(to);
            }
            RuleKind::Layer(name) => {
                put("@layer", to);
                if let Some(name) = name {
                    put(" ", to);
                    self.layer(*name, to);
                }
                grouped(to);
            }
            RuleKind::LayerNames(names) => {
                put("@layer ", to);
                for at in names.clone() {
                    put(if at > names.start { ", " } else { "" }, to);
                    self.layer(at, to);
                }
                put(";", to);
            }
            RuleKind::StartingStyle => {
                put("@starting-style", to);
                grouped(to);
            }
            RuleKind::Scope(from, until) => {
                put("@scope", to);
                for (before, of) in [(" (", from), (" to (", until)] {
                    if let Some(of) = of {
                        put(before, to);
                        to.extend(self.selectors(*of));
                        put(")", to);
                    }
                }
                grouped(to);
            }
            RuleKind::Keyframes(name) => {
                put("@", to);
                put(&self.word(at), to);
                put(" ", to);
                self.name(*name, to);
                put(" { \n", to);
                rest.push(Item::Text("}"));
                for kid in kids.iter().rev() {
                    rest.extend([Item::Text("\n"), Item::Rule(*kid), Item::Text("  ")]);
                }
            }
            RuleKind::Keyframe(places) => {
                put(&self.offsets(places), to);
                self.declarations(&self.block(at).css_text(self.store), to);
            }
            RuleKind::Import(place) => {
                let import = self.import(place);
                put("@import url(", to);
                string(import.address.into_iter(), to);
                put(")", to);
                match import.layer {
                    Some(name) if name.is_empty() => put(" layer", to),
                    Some(name) => {
                        put(" layer(", to);
                        to.extend(name);
                        put(")", to);
                    }
                    None => {}
                }
                if let Some(supports) = import.supports {
                    put(" supports(", to);
                    to.extend(supports);
                    put(")", to);
                }
                if !import.media.is_empty() {
                    put(" ", to);
                    put(&import.media, to);
                }
                put(";", to);
            }
            RuleKind::Namespace => {
                let [prefix, namespace] = self.namespace(at);
                put("@namespace ", to);
                if !prefix.is_empty() {
                    identifier(prefix.into_iter(), to);
                    put(" ", to);
                }
                put("url(", to);
                string(namespace.into_iter(), to);
                put(");", to);
            }
            RuleKind::Page(place) | RuleKind::Function(place) => {
                put("@", to);
                put(&self.word(at), to);
                if !place.is_empty() {
                    put(" ", to);
                    to.extend(self.collapsed(place));
                }
                put(" { ", to);
                to.extend(self.descriptors(at));
                rest.push(Item::Text("}"));
                for kid in kids.iter().rev() {
                    rest.extend([Item::Text(" "), Item::Rule(*kid)]);
                }
            }
            _ => {
                put("@", to);
                put(&self.word(at), to);
                let head = rule.place.start + 1 + self.word(at).len() as u32;
                let name = self.collapsed(&(head..rule.block.start.saturating_sub(1).max(head)));
                to.extend(name);
                let mut own = self.descriptors(at);
                own.pop();
                self.declarations(&own, to);
            }
        }
    }

    /// ` { … }`.
    fn declarations(&self, own: &[u16], to: &mut Vec<u16>) {
        put(" { ", to);
        to.extend(own);
        put(if own.is_empty() { "}" } else { " }" }, to);
    }

    /// The declarations and descriptors of a rule, each with a space behind it.
    fn descriptors(&self, at: u32) -> Vec<u16> {
        let rule = &self.sheet.rules[at as usize];
        let is_page = matches!(rule.kind, RuleKind::Page(_));
        let mut to = Vec::new();
        if is_page || matches!(rule.kind, RuleKind::PositionTry(_) | RuleKind::Margin(_)) {
            to = self.block(at).css_text(self.store);
            if !to.is_empty() {
                put(" ", &mut to);
            }
        }
        let own = rule.descriptors.start as usize..rule.descriptors.end as usize;
        for one in &self.sheet.descriptors[own] {
            let name: Vec<u16> = self.store.text(one.name).units().collect();
            // A page has properties beside its descriptors.
            if is_page && Of::named(self.store, &name).is_some() {
                continue;
            }
            to.extend(name);
            put(": ", &mut to);
            to.extend(self.value(&one.value));
            put("; ", &mut to);
        }
        to
    }

    /// The value of a descriptor.
    fn value(&self, place: &Place) -> Vec<u16> {
        tokenized(self.part(place), |text| {
            let mut to: Vec<u16> = Vec::new();
            for token in text.tokens {
                match token.kind {
                    Kind::Whitespace => put(" ", &mut to),
                    Kind::String => string(text.source.text(*token).into_iter(), &mut to),
                    Kind::Url => {
                        put("url(", &mut to);
                        string(text.source.text(*token).into_iter(), &mut to);
                        put(")", &mut to);
                    }
                    _ => {
                        let units = &text.source.units[token.start as usize..token.end as usize];
                        to.extend(units.iter().map(|unit| unit.unit()));
                    }
                }
            }
            to
        })
    }
}

/// The rules in another one, or those of the sheet itself, that the CSSOM has, in their order.
pub fn kids(sheet: &Sheet, of: Option<u32>) -> impl Iterator<Item = u32> {
    let range = match of {
        Some(of) => of + 1..sheet.rules[of as usize].behind,
        None => 0..sheet.rules.len() as u32,
    };
    let mut at = range.start;
    let next = move || {
        while at < range.end {
            let rule = &sheet.rules[at as usize];
            let own = at;
            at = rule.behind;
            let is_none = matches!(
                rule.kind,
                RuleKind::FontFeatures(_)
                    | RuleKind::PageDeclarations
                    | RuleKind::Property(_, None)
            );
            if !is_none {
                return Some(own);
            }
        }
        None
    };
    std::iter::from_fn(next)
}
