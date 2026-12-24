//! The web's interfaces as a page's scripts see them: Web IDL's functions around the algorithms of the DOM.
#![forbid(unsafe_code)]

pub mod character_data;
pub mod collection;
pub mod convert;
pub mod document;
pub mod element;
pub mod exception;
pub mod given;
pub mod markup;
pub mod member;
pub mod node;
pub mod parent;
pub mod platform;
pub mod reflect;
pub mod tree;
pub mod window;

pub use member::tables;
pub use window::open;

use member::Built;
use renderer_heap::Kind;
use renderer_idl::Home;

/// The records of this crate.
pub const KINDS: &[Kind] = &[
    Kind::of::<collection::Collection>(),
    Kind::of::<window::Window>(),
];

/// The interfaces a page finds, each with its algorithms: its own and those of the mixins it includes. One whose attributes all
/// reflect needs none.
#[rustfmt::skip]
const BUILT: &[(Home, &[&[Built]])] = &[
    (Home::DOMException, &[exception::MEMBERS]),
    (Home::EventTarget, &[]),
    (Home::Window, &[window::MEMBERS]),
    (Home::Node, &[node::MEMBERS]),
    (Home::Location, &[window::LOCATION]),
    (Home::Document, &[document::MEMBERS, window::WRITES, parent::PARENT, parent::BY_ID]),
    (Home::HTMLDocument, &[]),
    (Home::XMLDocument, &[]),
    (Home::DocumentType, &[character_data::DOCTYPE, parent::CHILD]),
    (Home::DocumentFragment, &[character_data::FRAGMENT, parent::PARENT, parent::BY_ID]),
    (Home::Element, &[element::MEMBERS, markup::ELEMENT, parent::PARENT, parent::BETWEEN_ELEMENTS, parent::CHILD]),
    (Home::CharacterData, &[character_data::MEMBERS, parent::BETWEEN_ELEMENTS, parent::CHILD]),
    (Home::Text, &[character_data::TEXT]),
    (Home::CDATASection, &[]),
    (Home::Comment, &[character_data::COMMENT]),
    (Home::ProcessingInstruction, &[character_data::INSTRUCTION]),
    (Home::NodeList, &[collection::NODE_LIST]),
    (Home::HTMLCollection, &[collection::HTML_COLLECTION]),
    (Home::DOMImplementation, &[document::IMPLEMENTATION]),
    (Home::HTMLTemplateElement, &[element::TEMPLATE]),
    (Home::HTMLElement, &[]),
    (Home::HTMLUnknownElement, &[]),
    (Home::SVGElement, &[]),
    (Home::MathMLElement, &[]),
];
