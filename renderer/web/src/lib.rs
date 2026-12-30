//! The web's interfaces as a page's scripts see them: Web IDL's functions around the algorithms of the DOM.
#![forbid(unsafe_code)]

pub mod abort;
pub mod activation;
pub mod address;
pub mod ambient;
pub mod animation;
pub mod attr;
pub mod audio;
pub mod auxiliary;
pub mod base64;
pub mod blob;
pub mod body;
pub mod boxes;
pub mod broadcast;
pub mod browser;
pub mod caches;
pub mod canvas;
mod capture;
pub mod channel;
pub mod character_data;
pub mod clone;
mod close_watcher;
pub mod collection;
pub mod coming;
mod command;
pub mod computed;
pub mod context_menu;
pub mod control;
pub mod convert;
pub mod cookie;
pub mod cookie_store;
pub mod crypto;
pub mod css;
pub mod custom_elements;
pub mod data_transfer;
pub mod details;
pub mod devices;
mod dialog;
mod direction;
pub mod document;
mod drag;
pub mod editing;
pub mod element;
pub mod encoding;
pub mod estimate;
pub mod event;
pub mod event_source;
pub mod event_timing;
pub mod exception;
pub mod exchange;
pub mod fetch;
pub mod file_chooser;
pub mod file_reader;
pub mod filling;
pub mod focus;
pub mod fonts;
pub mod form_data;
pub mod forms;
mod fragment;
pub mod frames;
mod fullscreen;
pub mod gauges;
pub mod geometry;
pub mod given;
pub mod handler;
pub mod headers;
pub mod history;
mod hits;
mod hover;
pub mod html_element;
pub mod hyperlink;
pub mod image;
pub mod import_map;
pub mod imports;
pub mod indexed_db;
mod inner_text;
pub mod intersection;
pub mod iterable;
pub mod javascript;
pub mod kept;
pub mod keyboard;
mod keys;
pub mod largest_paint;
pub mod layout_map;
pub mod layout_shift;
pub mod links;
pub mod load_timing;
pub mod loading;
pub mod locks;
pub mod long_task;
pub mod markup;
pub mod matrix;
pub mod media;
mod media_capabilities;
mod media_session;
mod media_source;
pub mod media_types;
pub mod member;
pub mod module;
pub mod moment;
pub mod mouse;
pub mod named;
mod navigation;
pub mod node;
pub mod notification;
mod number_input;
pub mod observable_array;
pub mod observer;
pub mod others;
pub mod own_page;
pub mod pace;
mod page_focus;
mod paint_timing;
pub mod parent;
pub mod performance;
mod permissions_policy;
pub mod person;
pub mod picker;
pub mod picture_document;
pub mod platform;
pub mod player;
pub mod plugins;
mod pointer;
mod popover;
pub mod push;
pub mod range;
pub mod referrer;
pub mod reflect;
pub mod refresh;
pub mod remote;
pub mod rendering;
pub mod reopen;
pub mod reporting;
pub mod request;
pub mod resize;
pub mod root;
pub mod saving;
pub mod scan;
pub mod scheduler;
pub mod scheme;
pub mod script;
mod scroll_anchor;
pub mod scroll_bar;
pub mod search_params;
pub mod security_policy;
pub mod select;
mod select_type;
pub mod selection;
mod sensors;
pub mod service_workers;
pub mod shadow;
pub mod shared_worker;
pub mod sheets;
mod shown;
pub mod simple_dialog;
pub mod smil;
pub mod source_set;
pub mod speech;
pub mod state;
pub mod stopping;
pub mod storage;
pub mod streams;
pub mod style;
pub mod stylesheet;
pub mod submission;
mod subtle;
pub mod svg;
mod svg_files;
pub mod svg_geometry;
pub mod svg_length;
pub mod svg_load;
pub mod tables;
pub mod talk;
pub mod target;
pub mod tasks;
mod temporal;
pub mod timeline;
mod toggling;
pub mod tokens;
mod touch;
pub mod traversal;
pub mod tree;
mod trusted_types;
mod typing;
pub mod uncalled;
pub mod unload;
pub mod url;
pub mod url_pattern;
mod url_record;
pub mod validity;
pub mod view;
pub mod visibility;
pub mod visit;
pub mod vitals;
pub mod wasm;
mod watched;
pub mod web_socket;
pub mod window;
mod window_features;
pub mod worker;
pub mod xml_markup;
pub mod xpath;

pub use member::tables;
pub use visit::open;

use member::Built;
use renderer_heap::Kind;
use renderer_idl::Home;

/// The records of this crate.
pub const KINDS: &[Kind] = &[
    Kind::of::<collection::Collection>(),
    Kind::of::<scroll_anchor::Anchors>(),
    Kind::of::<window::Window>(),
    Kind::of::<audio::Context>(),
    Kind::of::<audio::Unit>(),
    Kind::of::<audio::Dial>(),
    Kind::of::<audio::Sound>(),
    Kind::of::<window::Site>(),
    Kind::of::<frames::Frame>(),
    Kind::of::<window::Extent>(),
    Kind::of::<event::Occurrence>(),
    Kind::of::<target::Listeners>(),
    Kind::of::<target::Listener>(),
    Kind::of::<abort::Signal>(),
    Kind::of::<data_transfer::Transfer>(),
    Kind::of::<tasks::Task>(),
    Kind::of::<tasks::Loop>(),
    Kind::of::<rendering::Frames>(),
    Kind::of::<pace::Pace>(),
    Kind::of::<vitals::Vitals>(),
    Kind::of::<smil::Moving>(),
    Kind::of::<request::Request>(),
    Kind::of::<module::Script>(),
    Kind::of::<module::Graph>(),
    Kind::of::<import_map::ImportMap>(),
    Kind::of::<headers::Headers>(),
    Kind::of::<image::Loader>(),
    Kind::of::<svg_files::File>(),
    Kind::of::<player::Player>(),
    Kind::of::<media_source::Source>(),
    Kind::of::<media_source::buffer::Buffer>(),
    Kind::of::<media_source::buffer::TrackBuffer>(),
    Kind::of::<media_source::buffer::Piece>(),
    Kind::of::<media_source::buffer::Appended>(),
    Kind::of::<canvas::Context>(),
    Kind::of::<canvas::Track>(),
    Kind::of::<canvas::Act>(),
    Kind::of::<body::Response>(),
    Kind::of::<history::Past>(),
    Kind::of::<history::Stay>(),
    Kind::of::<navigation::Api>(),
    Kind::of::<navigation::Trip>(),
    Kind::of::<url_record::Address>(),
    Kind::of::<url::Of>(),
    Kind::of::<search_params::Params>(),
    Kind::of::<exchange::Exchange>(),
    Kind::of::<web_socket::Socket>(),
    Kind::of::<event_source::Source>(),
    Kind::of::<coming::Coming>(),
    Kind::of::<worker::Worker>(),
    Kind::of::<shared_worker::Shared>(),
    Kind::of::<service_workers::Container>(),
    Kind::of::<service_workers::Registered>(),
    Kind::of::<service_workers::Stood>(),
    Kind::of::<service_workers::scope::Service>(),
    Kind::of::<service_workers::scope::Extended>(),
    Kind::of::<root::Root>(),
    Kind::of::<root::Partition>(),
    Kind::of::<picker::Picker>(),
    Kind::of::<picker::Dates>(),
    Kind::of::<picker::Slides>(),
    Kind::of::<picker::Colours>(),
    Kind::of::<picker::Suggested>(),
    Kind::of::<picker::Choices>(),
    Kind::of::<others::Posting>(),
    Kind::of::<blob::Blob>(),
    Kind::of::<file_reader::Reader>(),
    Kind::of::<channel::Port>(),
    Kind::of::<security_policy::Policy>(),
    Kind::of::<reporting::Reporting>(),
    Kind::of::<security_policy::Container>(),
    Kind::of::<simple_dialog::Dialog>(),
    Kind::of::<editing::clipboard_promise::Leave>(),
    Kind::of::<drag::Drag>(),
    Kind::of::<storage::Area>(),
    Kind::of::<streams::readable::Readable>(),
    Kind::of::<streams::readable::Reader>(),
    Kind::of::<streams::readable::Source>(),
    Kind::of::<streams::bytes::Into>(),
    Kind::of::<streams::bytes::Request>(),
    Kind::of::<streams::writable::Writable>(),
    Kind::of::<streams::writable::Writer>(),
    Kind::of::<streams::transform::Transform>(),
    Kind::of::<streams::tee::Tee>(),
    Kind::of::<streams::pipe::Pipe>(),
    Kind::of::<streams::iterate::Iter>(),
    Kind::of::<cookie::Cookies>(),
    Kind::of::<fonts::Face>(),
    Kind::of::<caches::Kept>(),
    Kind::of::<caches::Caches>(),
    Kind::of::<caches::Queue>(),
    Kind::of::<fonts::FaceSet>(),
    Kind::of::<indexed_db::records::Records>(),
    Kind::of::<indexed_db::Factory>(),
    Kind::of::<indexed_db::Database>(),
    Kind::of::<indexed_db::ObjectStore>(),
    Kind::of::<indexed_db::Index>(),
    Kind::of::<indexed_db::Connection>(),
    Kind::of::<indexed_db::Transaction>(),
    Kind::of::<indexed_db::Request>(),
    Kind::of::<indexed_db::Cursor>(),
    Kind::of::<indexed_db::StoreHandle>(),
    Kind::of::<locks::Queue>(),
    Kind::of::<locks::Request>(),
    Kind::of::<url_pattern::Pattern>(),
];

/// Web IDL §3.3.11 [LegacyWindowAlias], of what is built, and Chrome 159's own alias.
const ALIASES: [(&str, &str); 4] = [
    ("FeaturePolicy", "PermissionsPolicy"),
    ("WebKitMutationObserver", "MutationObserver"),
    ("WebKitCSSMatrix", "DOMMatrix"),
    ("webkitURL", "URL"),
];

/// The interfaces a page finds in alphabetical order, each with its algorithms: its own and those of the mixins it includes. An HTML
/// element's needs none where all its attributes reflect.
#[rustfmt::skip]
const BUILT: &[(Home, &[&[Built]])] = &[
        (Home::AbortController, &[abort::CONTROLLER]),
    (Home::AbortSignal, &[abort::SIGNAL]),
        (Home::AbstractRange, &[range::ABSTRACT]),
    (Home::Attr, &[attr::ATTR]),
    (Home::AnalyserNode, &[audio::node::ANALYSER]),
    (Home::AudioBuffer, &[audio::buffer::BUFFER]),
    (Home::AudioBufferSourceNode, &[audio::node::PLAYER]),
    (Home::AudioContext, &[audio::context::CONTEXT]),
    (Home::AudioDestinationNode, &[audio::node::DESTINATION]),
    (Home::AudioListener, &[audio::node::LISTENER]),
    (Home::AudioNode, &[audio::node::NODE]),
    (Home::AudioParam, &[audio::param::PARAM]),
    (Home::AudioScheduledSourceNode, &[audio::node::SOURCE]),
    (Home::BaseAudioContext, &[audio::context::BASE, audio::node::FACTORIES]),
    (Home::BiquadFilterNode, &[audio::node::BIQUAD]),
    (Home::ChannelMergerNode, &[audio::node::MERGER]),
    (Home::ChannelSplitterNode, &[audio::node::SPLITTER]),
    (Home::ConstantSourceNode, &[audio::node::CONSTANT]),
    (Home::ConvolverNode, &[audio::node::CONVOLVER]),
    (Home::DelayNode, &[audio::node::DELAY]),
    (Home::DynamicsCompressorNode, &[audio::node::COMPRESSOR]),
    (Home::GainNode, &[audio::node::GAIN]),
    (Home::IIRFilterNode, &[audio::node::IIR]),
    (Home::OfflineAudioContext, &[audio::context::OFFLINE]),
(Home::OffscreenCanvas, &[canvas::OFFSCREEN]),
    (Home::OffscreenCanvasRenderingContext2D, canvas::CONTEXT),
    (Home::OscillatorNode, &[audio::node::OSCILLATOR]),
    (Home::PannerNode, &[audio::node::PANNER]),
    (Home::PeriodicWave, &[audio::context::WAVE]),
    (Home::ScriptProcessorNode, &[audio::node::SCRIPT]),
    (Home::StereoPannerNode, &[audio::node::STEREO]),
    (Home::WaveShaperNode, &[audio::node::SHAPER]),
    (Home::AudioProcessingEvent, &[event::NEW_ONE]),
    (Home::OfflineAudioCompletionEvent, &[event::NEW_ONE]),
        (Home::BarProp, &[browser::BAR]),
    (Home::BatteryManager, &[browser::BATTERY]),
    (Home::BeforeUnloadEvent, &[event::BEFORE_UNLOAD]),
    (Home::Blob, &[blob::BLOB]),
    (Home::BroadcastChannel, &[broadcast::CHANNEL]),
    (Home::ByteLengthQueuingStrategy, &[streams::BYTE_LENGTH]),
    (Home::Clipboard, &[editing::clipboard_promise::CLIPBOARD]),
    (Home::ClipboardItem, &[editing::clipboard_item::ITEM]),
    (Home::CaretPosition, &[view::CARET]),
    (Home::Cache, &[caches::CACHE]),
    (Home::CacheStorage, &[caches::STORAGE]),
    (Home::CanvasGradient, &[canvas::GRADIENT]),
    (Home::CanvasPattern, &[canvas::PATTERN]),
    (Home::CanvasRenderingContext2D, canvas::CONTEXT),
    (Home::CDATASection, &[]),
    (Home::CharacterData, &[character_data::MEMBERS, parent::BETWEEN_ELEMENTS, parent::CHILD]),
    (Home::CloseWatcher, &[close_watcher::CLOSE_WATCHER]),
    (Home::Comment, &[character_data::COMMENT]),
    (Home::CompositionEvent, &[event::NEW_ONE, keyboard::COMPOSITION]),
    (Home::DataTransfer, &[data_transfer::TRANSFER]),
    (Home::DataTransferItem, &[data_transfer::ITEM]),
    (Home::DataTransferItemList, &[data_transfer::LIST]),
    (Home::DeviceMotionEvent, &[event::NEW_ONE, sensors::MOTION]),
    (Home::DeviceMotionEventAcceleration, &[sensors::ACCELERATION]),
    (Home::DeviceMotionEventRotationRate, &[sensors::ROTATION]),
    (Home::DeviceOrientationEvent, &[event::NEW_ONE, sensors::ORIENTATION]),
    (Home::CookieChangeEvent, &[event::NEW_ONE]),
    (Home::CookieStore, &[cookie_store::STORE]),
    (Home::CountQueuingStrategy, &[streams::COUNT]),
    (Home::Crypto, &[crypto::MEMBERS]),
    (Home::TrustedHTML, &[trusted_types::VALUE]),
    (Home::TrustedScript, &[trusted_types::VALUE]),
    (Home::TrustedScriptURL, &[trusted_types::VALUE]),
    (Home::TrustedTypePolicy, &[trusted_types::POLICY]),
    (Home::TrustedTypePolicyFactory, &[trusted_types::FACTORY]),
    (Home::CryptoKey, &[subtle::KEY]),
    (Home::CSSConditionRule, &[stylesheet::CONDITION]),
    (Home::CSSContainerRule, &[stylesheet::CONTAINER]),
    (Home::Animation, &[animation::members::ANIMATION]),
    (Home::AnimationEffect, &[animation::effects::TIMED]),
    (Home::AnimationEvent, &[event::NEW_ONE]),
    (Home::AnimationPlaybackEvent, &[event::NEW_ONE]),
    (Home::AnimationTimeline, &[animation::members::TIMELINE]),
    (Home::CSSAnimation, &[animation::css::ANIMATION]),
    (Home::CSSTransition, &[animation::css::TRANSITION]),
    (Home::DocumentTimeline, &[animation::members::DOCUMENT_TIMELINE]),
    (Home::KeyframeEffect, &[animation::effects::EFFECT]),
    (Home::TransitionEvent, &[event::NEW_ONE]),
    (Home::CSSCounterStyleRule, &[]),
    (Home::CSSFontFaceRule, &[]),
    (Home::CSSFontFeatureValuesRule, &[]),
    (Home::CSSFontPaletteValuesRule, &[]),
    (Home::CSSFunctionDeclarations, &[]),
    (Home::CSSFunctionRule, &[]),
    (Home::CSSGroupingRule, &[stylesheet::GROUP]),
    (Home::CSSImportRule, &[]),
    (Home::CSSKeyframeRule, &[stylesheet::DECLARATIONS]),
    (Home::CSSKeyframesRule, &[stylesheet::KEYFRAMES]),
    (Home::CSSLayerBlockRule, &[]),
    (Home::CSSLayerStatementRule, &[]),
    (Home::CSSMarginRule, &[]),
    (Home::CSSMediaRule, &[]),
    (Home::CSSNamespaceRule, &[]),
    (Home::CSSNestedDeclarations, &[stylesheet::DECLARATIONS]),
    (Home::CSSPageRule, &[]),
    (Home::CSSPositionTryRule, &[]),
    (Home::CSSPropertyRule, &[]),
    (Home::CSSRule, &[stylesheet::RULE]),
    (Home::CSSRuleList, &[stylesheet::RULE_LIST]),
    (Home::CSSScopeRule, &[]),
    (Home::CSSStartingStyleRule, &[]),
    (Home::DeprecatedStorageQuota, &[browser::STORAGE_QUOTA]),
    (Home::Keyboard, &[layout_map::KEYBOARD]),
    (Home::KeyboardLayoutMap, &[layout_map::MAP]),
    (Home::Lock, &[locks::LOCK]),
    (Home::LockManager, &[locks::MANAGER]),
    (Home::MediaCapabilities, &[media_capabilities::MEMBERS]),
    (Home::MediaDevices, &[devices::DEVICES]),
    (Home::Notification, &[notification::MEMBERS]),
    (Home::NotificationEvent, &[event::NEW_ONE]),
    (Home::PushEvent, &[push::EVENT]),
    (Home::PushManager, &[push::MANAGER]),
    (Home::PushMessageData, &[push::DATA]),
    (Home::PushSubscription, &[push::SUBSCRIPTION]),
    (Home::PushSubscriptionChangeEvent, &[event::NEW_ONE]),
    (Home::PushSubscriptionOptions, &[push::OPTIONS]),
    (Home::PermissionsPolicy, &[permissions_policy::MEMBERS]),
    (Home::Scheduler, &[scheduler::SCHEDULER]),
    (Home::SpeechSynthesis, &[speech::SYNTHESIS]),
    (Home::SpeechSynthesisErrorEvent, &[event::NEW_ONE]),
    (Home::SpeechSynthesisEvent, &[event::NEW_ONE]),
    (Home::SpeechSynthesisUtterance, &[speech::UTTERANCE]),
    (Home::SpeechSynthesisVoice, &[]),
    (Home::StyleMedia, &[browser::STYLE_MEDIA]),
    (Home::SubtleCrypto, &[subtle::MEMBERS]),
    (
        Home::DedicatedWorkerGlobalScope,
        &[worker::DEDICATED, tasks::FRAMES],
    ),
    (Home::Client, &[service_workers::client::CLIENT]),
    (Home::Clients, &[service_workers::client::CLIENTS]),
    (Home::ExtendableEvent, &[event::NEW_ONE, service_workers::scope::EXTENDABLE]),
    (Home::ExtendableMessageEvent, &[event::NEW_ONE]),
    (Home::FetchEvent, &[event::NEW_ONE, service_workers::fetch_event::FETCH]),
    (Home::InstallEvent, &[event::NEW_ONE, service_workers::routes::INSTALL]),
    (Home::NavigationPreloadManager, &[service_workers::PRELOAD]),
    (Home::ServiceWorker, &[service_workers::WORKER]),
    (Home::ServiceWorkerContainer, &[service_workers::CONTAINER]),
    (Home::ServiceWorkerGlobalScope, &[service_workers::scope::GLOBAL]),
    (Home::ServiceWorkerRegistration, &[service_workers::REGISTRATION]),
    (Home::WindowClient, &[service_workers::client::WINDOW]),
    (Home::SharedWorker, &[shared_worker::WORKER]),
    (Home::SharedWorkerGlobalScope, &[shared_worker::GLOBAL]),
    (Home::Worker, &[worker::WORKER]),
    (Home::WorkerGlobalScope, &[worker::GLOBAL, fonts::SOURCE]),
    (Home::WorkerLocation, &[]),
    (Home::WorkerNavigator, &[]),
    (Home::DOMStringList, &[indexed_db::members::STRINGS]),
    (Home::IDBCursor, &[indexed_db::members::CURSOR]),
    (Home::IDBCursorWithValue, &[indexed_db::members::CURSOR_VALUE]),
    (Home::IDBDatabase, &[indexed_db::members::DATABASE]),
    (Home::IDBFactory, &[indexed_db::members::FACTORY]),
    (Home::IDBIndex, &[indexed_db::members::INDEX]),
    (Home::IDBKeyRange, &[indexed_db::members::RANGE]),
    (Home::IDBObjectStore, &[indexed_db::members::STORE]),
    (Home::IDBOpenDBRequest, &[]),
    (Home::IDBRecord, &[indexed_db::members::RECORD]),
    (Home::IDBRequest, &[indexed_db::members::REQUEST]),
    (Home::IDBTransaction, &[indexed_db::members::TRANSACTION]),
    (Home::IDBVersionChangeEvent, &[event::NEW_ONE, indexed_db::members::VERSION_CHANGE]),
    (Home::CSSStyleDeclaration, &[style::MEMBERS]),
    (Home::CSSStyleRule, &[stylesheet::STYLE_RULE, stylesheet::GROUP]),
    (Home::CSSStyleSheet, &[stylesheet::CSS_STYLE_SHEET]),
    (Home::CSSSupportsRule, &[]),
    (Home::CSSViewTransitionRule, &[]),
    (Home::CustomElementRegistry, &[custom_elements::REGISTRY]),
    (Home::CustomEvent, &[event::NEW_ONE, event::CUSTOM]),
    (Home::Document, &[
        document::MEMBERS,
        attr::DOCUMENT,
        animation::members::DOCUMENT,
        animation::members::SCOPE,
        markup::DOCUMENT,
                        ambient::DOCUMENT,
                browser::DOCUMENT,
                html_element::DOCUMENT,
                range::DOCUMENT,
                fonts::SOURCE,
                player::DOCUMENT,
                permissions_policy::DOCUMENT,
        fullscreen::DOCUMENT,
        fullscreen::SCOPE,
        selection::DOCUMENT,
        editing::exec::DOCUMENT,
        focus::SCOPE,
        view::SCOPE,
        view::DOCUMENT,
        view::CARETS,
        traversal::DOCUMENT,
        xpath::BASE,
        document::LOADING,
        document::COLLECTIONS,
        cookie::DOCUMENT,
        reopen::DOCUMENT,
        parent::PARENT,
        select::PARENT,
        parent::BY_ID,
        stylesheet::SCOPE,
    ]),
    (Home::DocumentFragment, &[
        character_data::FRAGMENT,
        parent::PARENT,
        select::PARENT,
        parent::BY_ID,
    ]),
    (Home::DocumentType, &[character_data::DOCTYPE, parent::CHILD]),
    (Home::DOMException, &[exception::MEMBERS]),
    (Home::DOMImplementation, &[document::IMPLEMENTATION]),
    (Home::DOMMatrix, matrix::MATRIX),
    (Home::DOMMatrixReadOnly, matrix::MATRIX_READ_ONLY),
    (Home::DOMParser, &[markup::PARSES]),
    (Home::DOMPoint, &[matrix::POINT]),
    (Home::DOMPointReadOnly, &[matrix::POINT_READ_ONLY]),
    (Home::DOMRect, &[geometry::RECT]),
    (Home::DOMRectList, &[geometry::LIST]),
    (Home::DOMRectReadOnly, &[geometry::READ_ONLY]),
    (Home::DOMStringMap, &[]),
    (Home::DOMTokenList, &[tokens::MEMBERS]),
    (Home::Element, &[
        animation::effects::ANIMATABLE,
        element::MEMBERS,
        fullscreen::ELEMENT,
        attr::ELEMENT,
        view::ELEMENT,
        capture::ELEMENT,
        shadow::ELEMENT,
        shadow::SLOTTABLE,
        markup::ELEMENT,
        markup::INNER,
        select::ELEMENT,
        parent::PARENT,
        select::PARENT,
        parent::BETWEEN_ELEMENTS,
        parent::CHILD,
    ]),
    (Home::Event, &[event::MEMBERS]),
    (Home::EventCounts, &[event_timing::COUNTS]),
    (Home::EventSource, &[event_source::MEMBERS]),
    (Home::EventTarget, &[target::MEMBERS]),
        (Home::External, &[browser::EXTERNAL]),
    (Home::File, &[blob::FILE]),
    (Home::FileList, &[blob::LIST]),
    (Home::FileReader, &[file_reader::MEMBERS]),
    (Home::FileReaderSync, &[file_reader::SYNC]),
    (Home::FontFace, &[fonts::FACE, fonts::DESCRIPTORS]),
    (Home::FontFaceSet, &[fonts::SET]),
    (Home::FontFaceSetLoadEvent, &[event::NEW_ONE]),
    (Home::FormData, &[form_data::FORM_DATA]),
    (Home::Headers, &[headers::MEMBERS]),
    (Home::History, &[history::HISTORY]),
    (Home::HTMLAnchorElement, &[hyperlink::LINK, hyperlink::TEXT]),
    (Home::HTMLAreaElement, &[hyperlink::LINK]),
    (Home::HTMLBaseElement, &[address::BASE]),
    (Home::HTMLButtonElement, &[forms::BUTTON, command::BUTTON, validity::CONTROL]),
    (Home::HTMLCanvasElement, &[canvas::ELEMENT]),
    (Home::HTMLAllCollection, &[collection::HTML_ALL_COLLECTION]),
    (Home::HTMLCollection, &[collection::HTML_COLLECTION]),
    (Home::HTMLDataListElement, &[forms::DATA_LIST]),
    (Home::HTMLDialogElement, &[dialog::DIALOG_ELEMENT]),
    (Home::HTMLDocument, &[]),
    (Home::HTMLElement, &[named::DATASET, style::INLINE, activation::ELEMENT, focus::ELEMENT, html_element::HTML, html_element::NONCE, inner_text::HTML, view::HTML, popover::ELEMENT]),
    (Home::HTMLFieldSetElement, &[forms::FIELD_SET, validity::CONTROL]),
    (Home::HTMLFormControlsCollection, &[collection::CONTROLS]),
    (Home::HTMLFormElement, &[forms::FORM, submission::FORM, validity::FORM]),
    (Home::HTMLFrameElement, &[frames::CONTENT]),
    (Home::HTMLIFrameElement, &[frames::CONTAINER, frames::CONTENT, permissions_policy::FRAME]),
    (Home::HTMLImageElement, &[image::MEMBERS]),
    (Home::HTMLAudioElement, &[player::AUDIO]),
    (Home::HTMLMediaElement, &[player::MEMBERS]),
    (Home::HTMLVideoElement, &[player::VIDEO]),
    (Home::MediaError, &[player::ERROR]),
    (Home::MediaSource, &[media_source::MEDIA_SOURCE]),
    (Home::SourceBuffer, &[media_source::buffer::MEMBERS]),
    (Home::SourceBufferList, &[media_source::LIST]),
    (Home::TimeRanges, &[player::RANGES]),
    (Home::VideoPlaybackQuality, &[player::QUALITY]),
    (Home::HTMLInputElement, &[image::INPUT, forms::INPUT, validity::CONTROL]),
    (Home::HTMLLabelElement, &[forms::LABEL]),
    (Home::HTMLLegendElement, &[forms::LEGEND]),
    (Home::HTMLLinkElement, &[stylesheet::LINK_STYLE]),
        (Home::HTMLMeterElement, &[gauges::METER]),
    (Home::HTMLOptionElement, &[forms::OPTION]),
    (Home::HTMLOptionsCollection, &[forms::OPTIONS]),
    (Home::HTMLOutputElement, &[forms::OUTPUT, validity::CONTROL]),
        (Home::HTMLProgressElement, &[gauges::PROGRESS]),
    (Home::HTMLScriptElement, &[script::SCRIPT]),
    (Home::HTMLSelectElement, &[forms::SELECT, validity::CONTROL]),
    (Home::HTMLSlotElement, &[shadow::SLOT]),
    (Home::HTMLStyleElement, &[stylesheet::LINK_STYLE, stylesheet::STYLE]),
        (Home::HTMLTableCellElement, &[tables::CELL]),
    (Home::HTMLTableElement, &[tables::TABLE]),
    (Home::HTMLTableRowElement, &[tables::ROW]),
    (Home::HTMLTableSectionElement, &[tables::SECTION]),
    (Home::HTMLTemplateElement, &[element::TEMPLATE]),
    (Home::HTMLTextAreaElement, &[forms::TEXT_AREA, validity::CONTROL]),
    (Home::HTMLTitleElement, &[&[script::TEXT]]),
    (Home::HTMLUnknownElement, &[]),
    (Home::IdleDeadline, &[tasks::IDLE]),
        (Home::ImageBitmap, &[canvas::BITMAP]),
    (Home::ImageBitmapRenderingContext, &[canvas::RENDERER]),
    (Home::ImageData, &[canvas::IMAGE_DATA]),
    (Home::InputEvent, &[event::NEW_ONE, keyboard::INPUT]),
    (Home::IntersectionObserver, &[intersection::OBSERVER]),
    (Home::IntersectionObserverEntry, &[intersection::ENTRY]),
        (Home::KeyboardEvent, &[event::NEW_ONE, keyboard::KEYBOARD]),
    (Home::LargestContentfulPaint, &[largest_paint::ENTRY]),
    (Home::LayoutShift, &[layout_shift::ENTRY]),
    (Home::LayoutShiftAttribution, &[layout_shift::SOURCE]),
    (Home::Location, &[history::LOCATION]),
    (Home::MathMLElement, &[named::DATASET, style::INLINE, focus::ELEMENT, html_element::NONCE]),
    (Home::MediaQueryList, &[media::LIST]),
    (Home::MessageChannel, &[channel::CHANNEL]),
    (Home::MessageEvent, &[event::NEW_ONE, event::MESSAGE]),
    (Home::MessagePort, &[channel::PORT]),
        (Home::MemoryInfo, &[browser::MEMORY]),
    (Home::MimeType, &[plugins::TYPE]),
    (Home::MimeTypeArray, &[plugins::LIST]),
    (Home::MouseEvent, &[event::NEW_ONE, mouse::MOUSE]),
    (Home::MutationObserver, &[observer::MEMBERS]),
    (Home::MutationRecord, &[observer::RECORD]),
    (Home::NamedNodeMap, &[attr::MAP]),
    (Home::ChapterInformation, &[media_session::CHAPTER]),
    (Home::MediaMetadata, &[media_session::METADATA]),
    (Home::MediaSession, &[media_session::SESSION]),
    (Home::NavigateEvent, &[event::NEW_ONE, navigation::EVENT]),
    (Home::Navigation, &[navigation::NAVIGATION]),
    (Home::NavigationActivation, &[navigation::ACTIVATION]),
    (Home::NavigationDestination, &[navigation::DESTINATION]),
    (Home::NavigationHistoryEntry, &[navigation::ENTRY]),
    (Home::NavigationPrecommitController, &[navigation::CONTROLLER]),
    (Home::NavigationTransition, &[navigation::TRANSITION]),
    (Home::Navigator, &[ambient::NAVIGATOR, ambient::NAVIGATOR_TEXTS, browser::NAVIGATOR, plugins::NAVIGATOR, fetch::BEACON, layout_map::NAVIGATOR, locks::NAVIGATOR, devices::NAVIGATOR, media_capabilities::NAVIGATOR, media_session::NAVIGATOR, editing::clipboard::NAVIGATOR, service_workers::NAVIGATOR]),
    (Home::NavigatorUAData, &[browser::HINTS]),
    (Home::NetworkInformation, &[browser::CONNECTION]),
    (Home::Node, &[node::MEMBERS]),
    (Home::NodeFilter, &[]),
    (Home::NodeIterator, &[traversal::ITERATOR]),
        (Home::NodeList, &[collection::NODE_LIST]),
        (Home::NodeRange, &[range::NODES]),
    (Home::Path2D, &[canvas::PATH_2D, canvas::PATH]),
    (Home::Performance, &[performance::PERFORMANCE, browser::PERFORMANCE, event_timing::PERFORMANCE]),
    (Home::PerformanceEntry, &[performance::ENTRY]),
    (Home::PerformanceMark, &[performance::MARK]),
    (Home::PerformanceMeasure, &[performance::MEASURE]),
        (Home::PerformanceNavigation, &[browser::NAVIGATION]),
    (Home::PerformanceNavigationTiming, &[load_timing::NAVIGATION, load_timing::NAVIGATION_TOO]),
    (Home::PerformanceObserver, &[timeline::OBSERVER]),
    (Home::PerformanceObserverEntryList, &[performance::ENTRIES]),
    (Home::PerformanceEventTiming, &[event_timing::ENTRY]),
    (Home::PerformanceLongTaskTiming, &[long_task::ENTRY]),
    (Home::PerformancePaintTiming, &[performance::PAINT]),
    (Home::PerformanceResourceTiming, &[load_timing::RESOURCE, load_timing::RESOURCE_TOO]),
    (Home::PerformanceServerTiming, &[load_timing::METRIC]),
    (Home::PerformanceTiming, &[performance::TIMING, performance::TIMING_JSON]),
    (Home::PerformanceTimingConfidence, &[load_timing::CONFIDENCE]),
        (Home::Permissions, &[browser::PERMISSION_LIST]),
    (Home::PermissionStatus, &[browser::PERMISSION]),
    (Home::Plugin, &[plugins::LIST, plugins::PLUGIN]),
    (Home::PluginArray, &[plugins::LIST, plugins::PLUGIN_LIST]),
    (Home::PointerEvent, &[event::NEW_ONE, mouse::POINTER]),
    (Home::ProcessingInstruction, &[character_data::INSTRUCTION]),
    (Home::PromiseRejectionEvent, &[event::NEW_ONE]),
    (Home::RadioNodeList, &[forms::RADIOS]),
        (Home::Range, &[range::RANGE]),
    (Home::ReadableByteStreamController, &[streams::BYTE_CONTROLLER]),
    (Home::ReadableStream, &[streams::READABLE]),
    (Home::ReadableStreamBYOBReader, &[streams::BYOB_READER]),
    (Home::ReadableStreamBYOBRequest, &[streams::BYOB_REQUEST]),
    (Home::ReadableStreamDefaultController, &[streams::DEFAULT_CONTROLLER]),
    (Home::ReadableStreamDefaultReader, &[streams::DEFAULT_READER]),
    (Home::Request, &[fetch::REQUEST, body::BODY]),
    (Home::ReportingObserver, &[reporting::OBSERVER]),
    (Home::Report, &[reporting::REPORT]),
    (Home::ReportBody, &[reporting::REPORT_BODY]),
    (Home::CSPViolationReportBody, &[reporting::VIOLATION_BODY]),
    (Home::ResizeObserver, &[resize::OBSERVER]),
    (Home::ResizeObserverEntry, &[resize::ENTRY]),
    (Home::ResizeObserverSize, &[resize::SIZE]),
    (Home::Response, &[body::RESPONSE, body::MADE_OF_JSON, body::BODY]),
    (Home::Selection, &[selection::MEMBERS]),
    (Home::ShadowRoot, &[animation::members::SCOPE, shadow::ROOT, focus::SCOPE, fullscreen::SCOPE, view::SCOPE, markup::INNER, stylesheet::SCOPE]),
        (Home::Screen, &[ambient::SCREEN, browser::SCREEN]),
    (Home::ScreenOrientation, &[browser::ORIENTATION]),
        (Home::StaticRange, &[range::STATIC]),
    (Home::Storage,  &[storage::MEMBERS]),
    (Home::StorageManager, &[browser::STORAGE]),
    (Home::StorageEvent, &[event::NEW_ONE, event::STORAGE]),
    (Home::StyleSheet, &[stylesheet::STYLE_SHEET]),
    (Home::StyleSheetList, &[stylesheet::SHEET_LIST]),
    (Home::SVGAElement, &[svg::LINK]),
    (Home::SVGAngle, &[svg::QUANTITY]),
    (Home::SVGAnimationElement, &[smil::members::ANIMATION]),
    (Home::SVGAnimatedAngle, &[svg::ANIMATED_OBJECT]),
    (Home::SVGAnimatedBoolean, &[svg::ANIMATED]),
    (Home::SVGAnimatedEnumeration, &[svg::ANIMATED]),
    (Home::SVGAnimatedInteger, &[svg::ANIMATED]),
    (Home::SVGAnimatedLength, &[svg::ANIMATED_OBJECT]),
    (Home::SVGAnimatedLengthList, &[svg::ANIMATED_OBJECT]),
    (Home::SVGAnimatedNumber, &[svg::ANIMATED]),
    (Home::SVGAnimatedNumberList, &[svg::ANIMATED_OBJECT]),
    (Home::SVGAnimatedPreserveAspectRatio, &[svg::ANIMATED_OBJECT]),
    (Home::SVGAnimatedRect, &[svg::ANIMATED_OBJECT]),
    (Home::SVGAnimatedString, &[svg::ANIMATED]),
    (Home::SVGAnimatedTransformList, &[svg::ANIMATED_OBJECT]),
    (Home::SVGElement, &[named::DATASET, style::INLINE, focus::ELEMENT, html_element::NONCE, svg::ELEMENT]),
    (Home::SVGGeometryElement, &[svg_geometry::GEOMETRY]),
    (Home::SVGGraphicsElement, &[svg::GRAPHICS, svg_geometry::GRAPHICS]),
    (Home::SVGTextContentElement, &[svg_geometry::TEXT]),
    (Home::SVGImageElement, &[image::IN_DRAWING]),
    (Home::SVGLength, &[svg::QUANTITY]),
    (Home::SVGLengthList, &[svg::LIST]),
    (Home::SVGMarkerElement, &[svg::MARKER]),
    (Home::SVGMatrix, &[svg::MATRIX, svg::MATRIX_MAKES]),
    (Home::SVGNumber, &[svg::NUMBER]),
    (Home::SVGNumberList, &[svg::LIST]),
    (Home::SVGPoint, &[svg::POINT, svg::POINT_MOVES]),
    (Home::SVGPointList, &[svg::LIST]),
    (Home::SVGPreserveAspectRatio, &[svg::RATIO]),
    (Home::SVGRect, &[svg::RECT]),
    (Home::SVGStringList, &[svg::LIST]),
    (Home::SVGStyleElement, &[stylesheet::LINK_STYLE, stylesheet::STYLE]),
    (Home::SVGSVGElement, &[svg::ROOT, parent::BY_ID, smil::members::ROOT]),
    (Home::SVGTransform, &[svg::TRANSFORM]),
    (Home::SVGTransformList, &[svg::LIST, svg::TRANSFORMS]),
    (Home::SVGUnitTypes, &[]),
    (Home::TaskAttributionTiming, &[long_task::PLACE]),
    (Home::TaskController, &[scheduler::CONTROLLER]),
    (Home::TaskPriorityChangeEvent, &[event::NEW_ONE]),
    (Home::TaskSignal, &[scheduler::SIGNAL]),
    (Home::TextEvent, &[event::TEXT]),
    (Home::TextMetrics, &[canvas::METRICS]),
    (Home::Text, &[character_data::TEXT, shadow::SLOTTABLE]),
    (Home::TextDecoder, &[encoding::DECODER]),
    (Home::TextDecoderStream, &[streams::DECODER]),
    (Home::TextEncoder, &[encoding::ENCODER]),
    (Home::TextEncoderStream, &[streams::ENCODER]),
    (Home::Touch, &[touch::TOUCH]),
    (Home::TouchEvent, &[event::NEW_ONE, touch::EVENT]),
    (Home::TouchList, &[touch::LIST]),
    (Home::TransformStream, &[streams::TRANSFORM]),
    (Home::TransformStreamDefaultController, &[streams::TRANSFORM_CONTROLLER]),
    (Home::TreeWalker, &[traversal::WALKER]),
    (Home::UIEvent, &[event::NEW_ONE, event::UI]),
    (Home::URL, &[url::URL, blob::URL]),
    (Home::URLPattern, &[url_pattern::PATTERNS]),
    (Home::URLSearchParams, &[search_params::PARAMS]),
        (Home::UserActivation, &[browser::ACTIVATION]),
    (Home::ValidityState, &[validity::STATE]),
        (Home::VisibilityStateEntry, &[]),
    (Home::VisualViewport, &[view::VIEWPORT]),
    (Home::Window, &[
        window::MEMBERS,
        storage::WINDOW,
        fetch::WINDOW,
        tasks::TIMERS,
        tasks::FRAMES,
        canvas::CREATES,
        crypto::WINDOW,
        trusted_types::WINDOW,
        indexed_db::members::WINDOW,
        caches::WINDOW,
        cookie_store::WINDOW,
        scheduler::WINDOW,
        speech::WINDOW,
        custom_elements::WINDOW,
        base64::WINDOW,
                ambient::WINDOW,
                simple_dialog::WINDOW,
        browser::WINDOW,
        frames::WINDOW,
                browser::BARS,
        selection::WINDOW,
        channel::WINDOW,
        media::WINDOW,
        computed::WINDOW,
        history::WINDOW,
        stopping::WINDOW,
        navigation::WINDOW,
                ambient::VIEWS,
        window_features::WINDOW,
        focus::WINDOW,
        view::WINDOW,
    ]),
    (Home::WebSocket, &[web_socket::MEMBERS]),
        (Home::WheelEvent, &[event::NEW_ONE, keyboard::WHEEL]),
    (Home::WritableStream, &[streams::WRITABLE]),
    (Home::WritableStreamDefaultController, &[streams::SINK_CONTROLLER]),
    (Home::WritableStreamDefaultWriter, &[streams::WRITER]),
    (Home::XMLDocument, &[]),
    (Home::XMLHttpRequest, &[exchange::MEMBERS]),
    (Home::XMLHttpRequestEventTarget, &[]),
    (Home::XMLHttpRequestUpload, &[]),
    (Home::XMLSerializer, &[xml_markup::SERIALIZES]),
    (Home::XPathEvaluator, &[xpath::EVALUATOR, xpath::BASE]),
    (Home::XPathExpression, &[xpath::EXPRESSION]),
    (Home::XPathResult, &[xpath::RESULT]),
];
