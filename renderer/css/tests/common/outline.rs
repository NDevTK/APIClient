//! What a sheet holds, a line for each rule: how deep it lies, the name of its interface in CSSOM, and its selectors or its name.

use renderer_base::Work;
use renderer_content::store::{Name, Store};
use renderer_css::serialize;
use renderer_css::sheet::{Reader, RuleKind, Sheet};
use std::task::Poll;

pub fn read(store: &Store, text: &str, work: u32) -> Sheet {
    let units: Vec<u16> = text.encode_utf16().collect();
    let mut reader = Reader::new(false);
    loop {
        if let Poll::Ready(sheet) = reader.step(&units, store, &mut Work::new(work)) {
            return sheet;
        }
    }
}

pub fn outline(store: &Store, sheet: &Sheet) -> Vec<String> {
    let list =
        |list| String::from_utf16_lossy(&serialize::selectors(store, &sheet.selectors, list));
    let name = |name: Name| store.text(name).to_string();
    let layer = |at: u32| {
        let parts = &sheet.layers[at as usize];
        parts
            .iter()
            .map(|part| name(*part))
            .collect::<Vec<_>>()
            .join(".")
    };
    let mut depth = Vec::new();
    let lines = sheet.rules.iter().enumerate().map(|(i, rule)| {
        while depth.last().is_some_and(|behind| *behind <= i as u32) {
            depth.pop();
        }
        let (kind, says) = match &rule.kind {
            RuleKind::Style(of) => ("Style", list(*of)),
            RuleKind::NestedDeclarations(_) => ("NestedDeclarations", String::new()),
            RuleKind::Import(_) => ("Import", String::new()),
            RuleKind::Namespace => ("Namespace", String::new()),
            RuleKind::Media(_) => ("Media", String::new()),
            RuleKind::Supports(..) => ("Supports", String::new()),
            RuleKind::Container(_) => ("Container", String::new()),
            RuleKind::Layer(at) => ("LayerBlock", at.map_or(String::new(), layer)),
            RuleKind::LayerNames(names) => {
                let names: Vec<_> = names.clone().map(layer).collect();
                ("LayerStatement", names.join(", "))
            }
            RuleKind::Scope(from, to) => {
                let part = |of: &Option<_>| of.map_or(String::new(), list);
                ("Scope", format!("{} to {}", part(from), part(to)))
            }
            RuleKind::StartingStyle => ("StartingStyle", String::new()),
            RuleKind::Keyframes(of) => ("Keyframes", name(*of)),
            RuleKind::Keyframe(places) => {
                let places = &sheet.offsets[places.start as usize..places.end as usize];
                let places: Vec<_> = places
                    .iter()
                    .map(|at| format!("{:.2}", at * 100.0))
                    .collect();
                ("Keyframe", places.join(", "))
            }
            RuleKind::FontFace => ("FontFace", String::new()),
            RuleKind::FontFeatureValues(_) => ("FontFeatureValues", String::new()),
            RuleKind::FontFeatures(_) | RuleKind::PageDeclarations => return String::new(),
            RuleKind::FontPaletteValues(of) => ("FontPaletteValues", name(*of)),
            RuleKind::CounterStyle(of) => ("CounterStyle", name(*of)),
            RuleKind::Property(_, None) => return String::new(),
            RuleKind::Property(of, _) => ("Property", name(*of)),
            RuleKind::PositionTry(of) => ("PositionTry", name(*of)),
            RuleKind::ViewTransition => ("ViewTransition", String::new()),
            RuleKind::Page(_) => ("Page", String::new()),
            RuleKind::Margin(of) => ("Margin", name(*of)),
            RuleKind::Function(_) => ("Function", String::new()),
            RuleKind::FunctionDeclarations => ("FunctionDeclarations", String::new()),
        };
        let line = format!("{} {kind} {says}", depth.len());
        if rule.behind > i as u32 + 1 {
            depth.push(rule.behind);
        }
        line.trim_end().to_owned()
    });
    lines.filter(|line| !line.is_empty()).collect()
}
