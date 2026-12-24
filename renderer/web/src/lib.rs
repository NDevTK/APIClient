//! The web's interfaces as a page's scripts see them: Web IDL's functions around the algorithms of the DOM.
#![forbid(unsafe_code)]

pub mod abort;
pub mod address;
pub mod ambient;
pub mod body;
pub mod channel;
pub mod character_data;
pub mod clone;
pub mod collection;
pub mod convert;
pub mod cookie;
pub mod crypto;
pub mod document;
pub mod element;
pub mod event;
pub mod exception;
pub mod fetch;
pub mod given;
pub mod handler;
pub mod headers;
pub mod markup;
pub mod member;
pub mod named;
pub mod node;
pub mod observer;
pub mod parent;
pub mod performance;
pub mod platform;
pub mod reflect;
pub mod request;
pub mod script;
pub mod select;
pub mod state;
pub mod storage;
pub mod target;
pub mod tasks;
pub mod timeline;
pub mod tokens;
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
    Kind::of::<event::Occurrence>(),
    Kind::of::<target::Listeners>(),
    Kind::of::<target::Listener>(),
    Kind::of::<abort::Signal>(),
    Kind::of::<tasks::Task>(),
    Kind::of::<tasks::Loop>(),
    Kind::of::<request::Request>(),
    Kind::of::<headers::Headers>(),
    Kind::of::<body::Response>(),
    Kind::of::<channel::Port>(),
    Kind::of::<storage::Area>(),
    Kind::of::<cookie::Cookies>(),
];

/// The interfaces a page finds, each with its algorithms: its own and those of the mixins it includes. One whose attributes all
/// reflect needs none.
#[rustfmt::skip]
const BUILT: &[(Home, &[&[Built]])] = &[
    (Home::DOMException, &[exception::MEMBERS]),
    (Home::EventTarget, &[target::MEMBERS]),
    (Home::Event, &[event::MEMBERS]),
    (Home::CustomEvent, &[event::NEW_ONE, event::CUSTOM]),
    (Home::UIEvent, &[event::NEW_ONE, event::UI]),
    (Home::MessageEvent, &[event::NEW_ONE, event::MESSAGE]),
    (Home::AbortController, &[abort::CONTROLLER]),
    (Home::AbortSignal, &[abort::SIGNAL]),
    (Home::Window, &[window::MEMBERS, storage::WINDOW, fetch::WINDOW, tasks::TIMERS, crypto::WINDOW, ambient::WINDOW, channel::WINDOW]),
    (Home::Navigator, &[ambient::NAVIGATOR, ambient::NAVIGATOR_TEXTS]),
    (Home::MessageChannel, &[channel::CHANNEL]),
    (Home::MessagePort, &[channel::PORT]),
    (Home::IdleDeadline, &[tasks::IDLE]),
    (Home::DOMTokenList, &[tokens::MEMBERS]),
    (Home::Storage, &[storage::MEMBERS]),
    (Home::Headers, &[headers::MEMBERS, headers::ITERATES]),
    (Home::Request, &[fetch::REQUEST, body::BODY]),
    (Home::Response, &[body::RESPONSE, body::MADE_OF_JSON, body::BODY]),
    (Home::Performance, &[performance::PERFORMANCE]),
    (Home::PerformanceEntry, &[performance::ENTRY]),
    (Home::PerformanceMark, &[performance::MARK]),
    (Home::PerformanceMeasure, &[performance::MEASURE]),
    (Home::PerformanceTiming, &[performance::TIMING, performance::TIMING_JSON]),
    (Home::MutationObserver, &[observer::MEMBERS]),
    (Home::MutationRecord, &[observer::RECORD]),
    (Home::PerformanceObserver, &[timeline::OBSERVER]),
    (Home::PerformanceObserverEntryList, &[performance::ENTRIES]),
    (Home::Crypto, &[crypto::MEMBERS]),
    (Home::Node, &[node::MEMBERS]),
    (Home::Location, &[window::LOCATION]),
    (Home::Document, &[document::MEMBERS, document::LOADING, document::COLLECTIONS, cookie::DOCUMENT, window::WRITES, parent::PARENT, select::PARENT, parent::BY_ID]),
    (Home::HTMLDocument, &[]),
    (Home::XMLDocument, &[]),
    (Home::DocumentType, &[character_data::DOCTYPE, parent::CHILD]),
    (Home::DocumentFragment, &[character_data::FRAGMENT, parent::PARENT, select::PARENT, parent::BY_ID]),
    (Home::Element, &[element::MEMBERS, markup::ELEMENT, select::ELEMENT, parent::PARENT, select::PARENT, parent::BETWEEN_ELEMENTS, parent::CHILD]),
    (Home::CharacterData, &[character_data::MEMBERS, parent::BETWEEN_ELEMENTS, parent::CHILD]),
    (Home::Text, &[character_data::TEXT]),
    (Home::CDATASection, &[]),
    (Home::Comment, &[character_data::COMMENT]),
    (Home::ProcessingInstruction, &[character_data::INSTRUCTION]),
    (Home::NodeList, &[collection::NODE_LIST]),
    (Home::HTMLCollection, &[collection::HTML_COLLECTION]),
    (Home::DOMImplementation, &[document::IMPLEMENTATION]),
    (Home::HTMLBaseElement, &[address::BASE]),
    (Home::HTMLImageElement, &[script::IMAGE]),
    (Home::HTMLScriptElement, &[script::SCRIPT]),
    (Home::HTMLTemplateElement, &[element::TEMPLATE]),
    (Home::DOMStringMap, &[]),
    (Home::HTMLElement, &[named::DATASET]),
    (Home::HTMLUnknownElement, &[]),
    (Home::SVGElement, &[named::DATASET]),
    (Home::MathMLElement, &[named::DATASET]),
];
