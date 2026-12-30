// Writes src/table.rs from the Web IDL files of @webref/idl: for each interface below its parent, its members with the
// types of what they take and give, and which attributes reflect (HTML §2.6.1). What Chrome does not have of them stands in
// lacks.txt, with its version, and is left out, and what it has beside them in chrome.idl, as far as it is built.
//
//   node renderer/idl/idl.mjs                    # writes the table
//   node renderer/idl/idl.mjs --check            # compares, and writes nothing
//   node renderer/idl/idl.mjs --ask <chrome>     # writes lacks.txt, and names what Chrome has beside the files
//
// What a window lacks stands in lacks.txt by its name, what a dedicated worker does behind `worker `, a shared one behind `shared `, and a service worker
// behind `service `.
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { ask } from "./ask.mjs";

// A worktree of the repository has the packages of the checkout it belongs to.
const common = execFileSync("git", ["rev-parse", "--path-format=absolute", "--git-common-dir"], { cwd: import.meta.dirname, encoding: "utf8" });
const packages = createRequire(existsSync(new URL("../../node_modules", import.meta.url)) ? import.meta.url : dirname(common) + "/package.json");
const { listAll } = packages("@webref/idl");
const { parse } = packages("webidl2");

const here = name => fileURLToPath(new URL(name, import.meta.url));
const FILE = here("src/table.rs");
const asked = process.argv.indexOf("--ask");
const lacks = new Set(asked < 0 ? readFileSync(here("lacks.txt"), "utf8").split("\n") : []);

// One a line and in alphabetical order, so that two changes that add some meet in none. A name may have a `*`. What a file declares beside these is no type a value can have.
const INTERFACES = `
  AbortController
  AbortSignal
  AbstractRange
  AnalyserNode
  Animation
  AnimationEffect
  AnimationEvent
  AnimationPlaybackEvent
  AnimationTimeline
  Attr
  AudioBuffer
  AudioBufferSourceNode
  AudioContext
  AudioDestinationNode
  AudioListener
  AudioNode
  AudioParam
  AudioProcessingEvent
  AudioScheduledSourceNode
  BarProp
  BaseAudioContext
  BatteryManager
  BeforeUnloadEvent
  BiquadFilterNode
  Blob
  BroadcastChannel
  ByteLengthQueuingStrategy
  CanvasGradient
  CanvasPattern
  CanvasRenderingContext2D
  CDATASection
  Cache
  CaretPosition
  CacheStorage
  ChannelMergerNode
  ChannelSplitterNode
  ChapterInformation
  CharacterData
  Client
  Clients
  Clipboard
  ClipboardEvent
  ClipboardItem
  CloseEvent
  CloseWatcher
  CommandEvent
  Comment
  CompositionEvent
  ConstantSourceNode
  ConvolverNode
  CookieChangeEvent
  CookieStore
  CountQueuingStrategy
  Crypto
  CryptoKey
  CSPViolationReportBody
  CSSAnimation
  CSSConditionRule
  CSSContainerRule
  CSSCounterStyleRule
  CSSFontFaceRule
  CSSFontFeatureValuesRule
  CSSFontPaletteValuesRule
  CSSFunctionDeclarations
  CSSFunctionRule
  CSSGroupingRule
  CSSImportRule
  CSSKeyframeRule
  CSSKeyframesRule
  CSSLayerBlockRule
  CSSLayerStatementRule
  CSSMarginRule
  CSSMediaRule
  CSSNamespaceRule
  CSSNestedDeclarations
  CSSPageRule
  CSSPositionTryRule
  CSSPropertyRule
  CSSRule
  CSSRuleList
  CSSScopeRule
  CSSStartingStyleRule
  CSSStyleDeclaration
  CSSStyleRule
  CSSStyleSheet
  CSSSupportsRule
  CSSTransition
  CSSViewTransitionRule
  CustomElementRegistry
  CustomEvent
  DataTransfer
  DataTransferItem
  DataTransferItemList
  DedicatedWorkerGlobalScope
  DelayNode
  DeprecatedStorageQuota
  DeviceMotionEvent
  DeviceMotionEventAcceleration
  DeviceMotionEventRotationRate
  DeviceOrientationEvent
  Document
  DocumentFragment
  DocumentTimeline
  DocumentType
  DOMException
  DOMImplementation
  DOMMatrix
  DOMMatrixReadOnly
  DOMParser
  DOMPoint
  DOMPointReadOnly
  DOMRect
  DOMRectList
  DOMRectReadOnly
  DOMStringMap
  DOMStringList
  DOMTokenList
  DragEvent
  DynamicsCompressorNode
  Element
  ErrorEvent
  Event
  EventCounts
  EventSource
  EventTarget
  ExtendableEvent
  ExtendableMessageEvent
  External
  FetchEvent
  File
  FileList
  FileReader
  FileReaderSync
  FocusEvent
  FontFace
  FontFaceSet
  FontFaceSetLoadEvent
  FormData
  FormDataEvent
  GainNode
  HashChangeEvent
  Headers
  History
  HTML*Element
  HTMLAllCollection
  HTMLCollection
  HTMLDocument
  HTMLFormControlsCollection
  HTMLOptionsCollection
  IDB*
  IdleDeadline
  IIRFilterNode
  ImageBitmap
  ImageBitmapRenderingContext
  ImageData
  InputEvent
  InstallEvent
  IntersectionObserver
  IntersectionObserverEntry
  Keyboard
  KeyboardEvent
  KeyboardLayoutMap
  KeyframeEffect
  LargestContentfulPaint
  LayoutShift
  LayoutShiftAttribution
  Location
  Lock
  LockManager
  MathMLElement
  MediaCapabilities
  MediaDevices
  MediaMetadata
  MediaSession
  MediaSource
  MediaError
  MediaQueryList
  MediaQueryListEvent
  MemoryInfo
  MessageChannel
  MessageEvent
  MessagePort
  MimeType
  MimeTypeArray
  MouseEvent
  MutationObserver
  MutationRecord
  NamedNodeMap
  NavigateEvent
  Navigation
  NavigationActivation
  NavigationCurrentEntryChangeEvent
  NavigationDestination
  NavigationHistoryEntry
  NavigationPrecommitController
  NavigationPreloadManager
  NavigationTransition
  Navigator
  NavigatorUAData
  NetworkInformation
  Node
  NodeFilter
  NodeIterator
    NodeList
  NodeRange
  Notification
  NotificationEvent
  OfflineAudioCompletionEvent
  OfflineAudioContext
  OffscreenCanvas
  OffscreenCanvasRenderingContext2D
  OscillatorNode
  PageTransitionEvent
  PannerNode
  Path2D
  Performance
  PerformanceEntry
  PerformanceEventTiming
  PerformanceLongTaskTiming
  PerformanceMark
  PerformanceMeasure
  PerformanceNavigation
  PerformanceNavigationTiming
  PerformanceObserver
  PerformanceObserverEntryList
  PerformancePaintTiming
  PerformanceResourceTiming
  PerformanceServerTiming
  PerformanceTiming
  PerformanceTimingConfidence
  PeriodicWave
  Permissions
  PermissionsPolicy
  PermissionStatus
  Plugin
  PluginArray
  PointerEvent
  PopStateEvent
  ProcessingInstruction
  ProgressEvent
  PushEvent
  PushManager
  PushMessageData
  PushSubscription
  PushSubscriptionChangeEvent
  PushSubscriptionOptions
  PromiseRejectionEvent
  RadioNodeList
  Range
  ReadableByteStreamController
  ReadableStream
  ReadableStreamBYOBReader
  ReadableStreamBYOBRequest
  ReadableStreamDefaultController
  ReadableStreamDefaultReader
  Report
  ReportBody
  ReportingObserver
  Request
  ResizeObserver
  ResizeObserverEntry
  ResizeObserverSize
  Response
  Scheduler
  Screen
  ScreenOrientation
  ScriptProcessorNode
  SecurityPolicyViolationEvent
  Selection
  ServiceWorker
  ServiceWorkerContainer
  ServiceWorkerGlobalScope
  ServiceWorkerRegistration
  SharedWorker
  SharedWorkerGlobalScope
  ShadowRoot
  SourceBuffer
  SourceBufferList
  SpeechSynthesis
  SpeechSynthesisErrorEvent
  SpeechSynthesisEvent
  SpeechSynthesisUtterance
  SpeechSynthesisVoice
  StaticRange
  StereoPannerNode
  Storage
  StorageEvent
  StorageManager
  StyleMedia
  StyleSheet
  StyleSheetList
  SubmitEvent
  SubtleCrypto
  SVG*
  TaskAttributionTiming
  TaskController
  TaskPriorityChangeEvent
  TaskSignal
  Text
  TextDecoder
  TextDecoderStream
  TextEncoder
  TextEncoderStream
  TextEvent
  TextMetrics
  TimeRanges
  VideoPlaybackQuality
  ToggleEvent
  Touch
  TouchEvent
  TouchList
  TransformStream
  TransformStreamDefaultController
  TransitionEvent
  TreeWalker
  TrustedHTML
  TrustedScript
  TrustedScriptURL
  TrustedTypePolicy
  TrustedTypePolicyFactory
  UIEvent
  URL
  URLPattern
  URLSearchParams
  UserActivation
  ValidityState
  VisibilityStateEntry
  VisualViewport
  WaveShaperNode
  WebSocket
  WheelEvent
  Window
  WindowClient
  Worker
  WorkerGlobalScope
  WorkerLocation
  WorkerNavigator
  WritableStream
  WritableStreamDefaultController
  WritableStreamDefaultWriter
  XMLDocument
  XMLHttpRequest
  XMLHttpRequestEventTarget
  XMLHttpRequestUpload
  XMLSerializer
  XPathEvaluator
  XPathExpression
  XPathResult
`.trim().split(/\s+/);

// What Chrome calls an enumeration that the standard has another name for.
const ENUMERATIONS = { RunningStatus: "RunningStatusEnum", SameSiteCookiesType: "SharedWorkerSameSiteCookies" };

// HTML §2.3.3 Keywords and enumerated attributes, and which IDL attributes are "limited to only known values": the standard
// says both in its text alone. [keywords, missing value default, invalid value default, the state of the empty string], where a
// keyword written a=b is b's state too. As null: no keyword to give.
const CORS = ["anonymous use-credentials", null, "anonymous", "anonymous"]; // §2.5.4
const LAZY = ["lazy eager", "eager", "eager"]; // §2.5.7
const LAZY_IN_CHROME = ["lazy eager", "auto", "auto"]; // of img and iframe in Chrome 159: web/tests/cases/reflect.txt
const PRIORITY = ["high low auto", "auto", "auto"]; // §2.5.8
const REFERRER = // §2.5.5
  ["no-referrer no-referrer-when-downgrade same-origin origin strict-origin origin-when-cross-origin strict-origin-when-cross-origin unsafe-url", "", ""];
const ENCTYPE = "application/x-www-form-urlencoded multipart/form-data text/plain";
const KNOWN = {
  "HTMLElement.dir": ["ltr rtl auto"], // §3.2.6.4
  "HTMLElement.popover": ["auto manual hint", null, "manual", "auto"], // §6.12
  "ElementContentEditable.enterKeyHint": ["enter done go next previous search send"], // §6.8.10
  "ElementContentEditable.inputMode": ["none text tel url email numeric decimal search"], // §6.8.9
  // §4.2.4 has every destination a preload can have; Chrome 159 knows these alone (web/tests/cases/reflect.txt).
  "HTMLLinkElement.as": ["fetch font image script style track"],
  "HTMLLinkElement.crossOrigin": CORS,
  "HTMLLinkElement.fetchPriority": PRIORITY,
  "HTMLLinkElement.referrerPolicy": REFERRER,
  "HTMLAnchorElement.referrerPolicy": REFERRER, // §4.6.3
  "HTMLAreaElement.referrerPolicy": REFERRER,
  "HTMLImageElement.crossOrigin": CORS, // §4.8.3
  "HTMLImageElement.decoding": ["sync async auto", "auto", "auto"],
  "HTMLImageElement.fetchPriority": PRIORITY,
  "HTMLImageElement.loading": LAZY_IN_CHROME,
  "HTMLImageElement.referrerPolicy": REFERRER,
  "HTMLIFrameElement.loading": LAZY_IN_CHROME, // §4.8.5
  "HTMLIFrameElement.referrerPolicy": REFERRER,
  "HTMLTrackElement.kind": ["subtitles captions descriptions chapters metadata", "subtitles", "metadata"], // §4.8.10
  "HTMLMediaElement.crossOrigin": CORS, // §4.8.11.2
  "HTMLMediaElement.loading": LAZY,
  "HTMLMediaElement.preload": ["auto none metadata", "metadata", "metadata", "auto"], // §4.8.11.5
  "HTMLTableCellElement.scope": ["row col rowgroup colgroup"], // §4.9.10
  "HTMLFormElement.autocomplete": ["on off", "on", "on"], // §4.10.3
  "HTMLFormElement.method": ["get post dialog", "get", "get"], // §4.10.19.6
  "HTMLFormElement.enctype": [ENCTYPE, ENCTYPE.split(" ")[0], ENCTYPE.split(" ")[0]],
  "HTMLFormElement.encoding": [ENCTYPE, ENCTYPE.split(" ")[0], ENCTYPE.split(" ")[0], undefined, "enctype"],
  "HTMLInputElement.formMethod": ["get post dialog", null, "get"],
  "HTMLButtonElement.formMethod": ["get post dialog", null, "get"],
  "HTMLInputElement.formEnctype": [ENCTYPE, null, ENCTYPE.split(" ")[0]],
  "HTMLButtonElement.formEnctype": [ENCTYPE, null, ENCTYPE.split(" ")[0]],
  "HTMLInputElement.type": // §4.10.5
    ["hidden text search tel url email password date month week time datetime-local number range color checkbox radio file submit image reset button", "text", "text"],
  "HTMLInputElement.colorSpace": ["limited-srgb display-p3", "limited-srgb", "limited-srgb"], // §4.10.5.1.14
  "PopoverTargetAttributes.popoverTargetAction": ["toggle show hide", "toggle", "toggle"], // §6.12.1
  "HTMLScriptElement.crossOrigin": CORS, // §4.12.1
  "HTMLScriptElement.fetchPriority": PRIORITY,
  "HTMLScriptElement.referrerPolicy": REFERRER,
  "HTMLTemplateElement.shadowRootMode": ["open closed"], // §4.12.3
  "HTMLTemplateElement.shadowRootSlotAssignment": ["named manual", "named", "named"],
};

// The names that HTML §4.10.6 and §6.12.1 give attributes that the files leave unsaid.
const CONTENT = { commandForElement: "commandfor", popoverTargetElement: "popovertarget" };

// What HTML's text says of a reflecting attribute beside its IDL: "limited to only positive numbers and has a default value of 20".
const SAYS = { "HTMLInputElement.size": "[ReflectPositive, ReflectDefault=20]" }; // §4.10.5.3.3

// Types that Chrome 159 gives an attribute or an argument in the place of the file's (web/tests/cases/reflect.txt).
const TYPES = {
  "Document.caretPositionFromPoint.x": "float", // page/tests/cases/caret.txt
  "Document.caretPositionFromPoint.y": "float",
  "HTMLScriptElement.referrerPolicy": "DOMString?",
  // page/tests/cases/trusted-types.txt
  "HTMLEmbedElement.src": "(TrustedScriptURL or USVString)",
  "HTMLObjectElement.codeBase": "(TrustedScriptURL or DOMString)",
  "HTMLObjectElement.data": "(TrustedScriptURL or USVString)",
  "HTMLScriptElement.src": "(TrustedScriptURL or USVString)",
  "HTMLScriptElement.text": "(TrustedScript or DOMString)",
  "MediaMetadata.artwork": "FrozenArray<MediaImage>", // page/tests/cases/mediasession.txt
  // page/tests/cases/offscreen.txt
  "OffscreenCanvas.constructor.height": "[EnforceRange] unsigned long",
  "OffscreenCanvas.constructor.width": "[EnforceRange] unsigned long",
  "OffscreenCanvas.getContext.contextId": "OffscreenRenderingContextType",
  "OffscreenCanvas.height": "[EnforceRange] unsigned long",
  "OffscreenCanvas.width": "[EnforceRange] unsigned long",
  // Chrome 159 has no CSSStyleProperties: its members are those of the interface above it.
  "ElementCSSInlineStyle.style": "CSSStyleDeclaration",
  "CSSFontFaceRule.style": "CSSStyleDeclaration",
  "CSSKeyframeRule.style": "CSSStyleDeclaration",
  "CSSMarginRule.style": "CSSStyleDeclaration",
  "CSSNestedDeclarations.style": "CSSStyleDeclaration",
  "CSSPageRule.style": "CSSStyleDeclaration",
  "CSSStyleRule.style": "CSSStyleDeclaration",
};
const given = name => TYPES[name] && parse(`interface X { attribute ${TYPES[name]} x; };`)[0].members[0].idlType;

// The interface that Chrome 159 has above one, where it is not the file's.
const PARENTS = { CSSStyleRule: "CSSRule", Range: "NodeRange", StaticRange: "NodeRange" };
const parentOf = node => PARENTS[node.name] ?? node.inheritance;

const known = new Set();
const all = [];
for (const [file, idl] of Object.entries(await listAll()).sort(([a], [b]) => (a < b ? -1 : 1))) {
  for (const node of await idl.parse()) all.push({ ...pick(node), file, node });
}
for (const node of parse(readFileSync(here("chrome.idl"), "utf8"))) {
  // What a file has as a dictionary and Chrome as an interface is that alone.
  if (node.type === "interface") all.splice(0, all.length, ...all.filter(of => of.type !== "dictionary" || of.name !== node.name));
  all.push({ ...pick(node), file: "chrome", node });
}
function pick(node) {
  return { type: node.type, name: node.name, partial: node.partial };
}
const wanted = new RegExp(`^(${INTERFACES.map(name => name.replace("*", ".*")).join("|")})$`);

const attribute = (of, name) => of.extAttrs.find(attribute => attribute.name === name);

// Web IDL §3.3.7 [Exposed], as the bits of `global` in src/lib.rs: in which kinds of global object something is. A worklet is none yet.
const GLOBALS = { Window: 1, DedicatedWorker: 2, SharedWorker: 4, ServiceWorker: 8, Worker: 14 };
function exposure(node) {
  const exposed = attribute(node, "Exposed");
  if (!exposed) return 0;
  if (exposed.rhs.type === "*") return 15;
  return [exposed.rhs.value].flat().reduce((bits, value) => bits | (GLOBALS[value.value ?? value] ?? 0), 0);
}
// Without what Chrome lacks: what stands before a name in lacks.txt, by the place of the bit.
const LACKS = ["", "worker ", "shared ", "service "];
const less = (bits, name) => LACKS.reduce((left, before, i) => lacks.has(before + name) ? left & ~(1 << i) : left, bits);
const declared = (type, name) => all.filter(node => node.type === type && node.name === name).map(({ node }) => node);

// Interfaces, a parent before what has it.
const homes = [];
function place(name) {
  if (homes.some(home => home.name === name)) return;
  const node = [...declared("interface", name), ...declared("callback interface", name)].find(node => !node.partial);
  if (!node) throw new Error(`no file declares the interface ${name}`);
  if (parentOf(node)) place(parentOf(node));
  homes.push(node);
}
const names = all
  .filter(({ type, partial, name, node }) => type.endsWith("interface") && !partial && wanted.test(name) && less(exposure(node), name))
  .map(({ name }) => name);
for (const name of INTERFACES) names.filter(found => new RegExp(`^${name.replace("*", ".*")}$`).test(found)).sort().forEach(place);
const isHome = name => homes.some(home => home.name === name);

const quote = text => JSON.stringify(text);
const list = (of, items) => (items.length ? `&[${items.join(", ")}]` : "&[]");

const INTEGERS = { byte: [8, true], octet: [8, false], short: [16, true], "unsigned short": [16, false], long: [32, true],
  "unsigned long": [32, false], "long long": [64, true], "unsigned long long": [64, false] };
const BUFFERS = /^(ArrayBuffer|SharedArrayBuffer|DataView|(Int|Uint|Float|BigInt|BigUint)\d+(Clamped)?Array)$/;
const dictionaries = new Map();
// Every type once, by how it is written, with a name that its own parts say: so one more is one more line of the table and changes
// no other. What a member takes is the type's place in the table, which a conversion that rests can keep.
const types = new Map();
const large = text => text[0].toUpperCase() + text.slice(1);
const typeNumber = (of, attributes) => {
  const { written, name } = typeOf(of, attributes);
  return numbered(written, name);
};
function numbered(written, name) {
  if (name.length > 80) name = `${name.slice(0, 60)}${createHash("sha256").update(name).digest("hex").slice(0, 8)}`;
  const known = types.get(written);
  if (known && known !== name) throw new Error(`${written} has the names ${known} and ${name}`);
  if (!known && [...types.values()].includes(name)) throw new Error(`two types have the name ${name}`);
  types.set(written, name);
  return `T::${name} as _`;
}
const nameOf = number => number.slice(3, -5);

const orNull = (of, nullable) => ({ extAttrs: of.extAttrs, idlType: of.idlType, generic: of.generic, union: of.union, nullable });

// Web IDL §2.13.32 "flattened member types", where a member that may be null still says so.
function flattened(of) {
  return of.idlType.flatMap(type => {
    const named = !type.union && !type.generic && all.find(node => node.name === type.idlType && !node.partial);
    const is = named?.type === "typedef" ? named.node.idlType : type;
    if (!is.union) return [type];
    return flattened(is).map(member => orNull(member, member.nullable || is.nullable || type.nullable));
  });
}

// The type as Rust writes it, with the places of those inside it, and its name. Extended attributes may stand at the type or at what
// has it.
function typeOf(of, attributes = []) {
  attributes = [...attributes, ...of.extAttrs];
  if (of.nullable) {
    const inner = typeNumber(orNull(of, false), attributes);
    return { written: `Nullable(${inner})`, name: `${nameOf(inner)}OrNull` };
  }
  if (of.union) {
    const members = flattened(of);
    const numbers = members.map(type => typeNumber(orNull(type, false)));
    const union = { written: `Union(${list("u16", numbers)})`, name: numbers.map(nameOf).join("Or") };
    if (!members.some(type => type.nullable)) return union;
    const inner = numbered(union.written, union.name);
    return { written: `Nullable(${inner})`, name: `${nameOf(inner)}OrNull` };
  }
  const has = name => attributes.some(attribute => attribute.name === name);
  if (of.generic) {
    const inner = of.idlType.map(type => typeNumber(type));
    const names = { sequence: "Sequence", async_sequence: "AsyncSequence", FrozenArray: "Frozen", ObservableArray: "Observable", Promise: "Promise", record: "Record" };
    if (!names[of.generic]) throw new Error(`the type ${of.generic}`);
    return { written: `${names[of.generic]}(${inner.join(", ")})`, name: `${names[of.generic]}Of${inner.map(nameOf).join("To")}` };
  }
  const name = of.idlType;
  const is = (written, name = written) => ({ written, name });
  if (INTEGERS[name]) {
    const how = has("EnforceRange") ? "Enforced" : has("Clamp") ? "Clamped" : "Wrapped";
    const said = name.split(" ").map(large).join("");
    return is(`Integer(${INTEGERS[name].join(", ")}, ${how})`, how === "Wrapped" ? said : how + said);
  }
  switch (name) {
    case "any": case "undefined": case "boolean": case "object": case "symbol": return is(large(name));
    case "bigint": return is("BigInt");
    case "double": case "float": return is(`Double(${name === "float"}, false)`, large(name));
    case "unrestricted double": case "unrestricted float": return is(`Double(${name.endsWith("float")}, true)`, name.split(" ").map(large).join(""));
    case "DOMString": case "CSSOMString": return has("LegacyNullToEmptyString") ? is("Text(NullIsEmpty)", "NullIsEmptyString") : is("Text(Plain)", "DOMString");
    case "USVString": return is("Text(Scalar)", name);
    case "ByteString": return is("Text(Bytes)", name);
    case "WindowProxy": return is("Window", name);
  }
  if (BUFFERS.test(name)) return is(`Buffer(${quote(name)})`, name);
  if (isHome(name)) return is(`Is(Home::${name})`, name);
  // What Chrome has comes behind the standards' files.
  const found = all.findLast(node => node.name === name && !node.partial);
  if (!found) throw new Error(`no file declares the type ${name}`);
  const { type, node } = found;
  switch (type) {
    case "typedef": return typeOf(node.idlType, attributes);
    case "enum": return is(`Enumeration(${quote(ENUMERATIONS[name] ?? name)}, ${list("&str", node.values.map(value => quote(value.value)))})`, name);
    case "callback": return attribute(node, "LegacyTreatNonObjectAsNull") ? is("Handler") : is("Callback");
    case "callback interface": {
      const run = node.members.find(member => member.type === "operation").name;
      return is(`CallbackInterface(${quote(run)})`, `Calls${large(run)}`);
    }
    case "interface": return is(`Unbuilt(${quote(name)})`, name);
    case "dictionary": return is(`Fields(&${dictionaryOf(node)})`, name);
  }
  throw new Error(`the type ${name} is a ${type}`);
}

// Members of dictionaries that Chrome 159 never reads, as its getters tell: `--ask` sees interfaces alone.
const UNREAD = new Set(["ClipboardItemOptions.presentationStyle"]);

// Members that a standard requires and Chrome 159 looks for itself: testing/wire_routes_native.mjs.
const LOOKED_FOR = new Set(["RouterRule.condition", "RouterRule.source"]);

// Members that take null in a standard and as any other value in Chrome 159.
const NEVER_NULL = new Set(["PushEventInit.data"]);

// Rust's name of a dictionary, which is written once and may lead back to itself.
function dictionaryOf(node) {
  const constant = node.name.replace(/([a-z])([A-Z])/g, "$1_$2").toUpperCase();
  if (dictionaries.has(constant)) return constant;
  dictionaries.set(constant, "");
  const parent = node.inheritance ? `Some(&${dictionaryOf(declared("dictionary", node.inheritance).find(node => !node.partial))})` : "None";
  const read = member => !UNREAD.has(`${node.name}.${member.name}`);
  const members = declared("dictionary", node.name).flatMap(node => node.members).filter(read).sort((a, b) => (a.name < b.name ? -1 : 1));
  const rows = members.map(member => {
    const given = member.required && !LOOKED_FOR.has(`${node.name}.${member.name}`) ? "Required" : defaultOf(member);
    if (NEVER_NULL.has(`${node.name}.${member.name}`)) {
      const type = Object.create(member.idlType, { nullable: { value: false } });
      return `    (${quote(member.name)}, ${typeNumber(type, member.extAttrs)}, Optional),\n`;
    }
    return `    (${quote(member.name)}, ${typeNumber(member.idlType, member.extAttrs)}, ${given}),\n`;
  });
  dictionaries.set(constant, `static ${constant}: Dictionary = Dictionary { name: ${quote(node.name)}, parent: ${parent}, members: &[\n${rows.join("")}] };\n`);
  return constant;
}

function defaultOf(of) {
  if (!of.default) return "Optional";
  const { type, value, negative } = of.default;
  switch (type) {
    case "null": return "Default(Literal::Null)";
    case "boolean": return `Default(Literal::Boolean(${value}))`;
    case "string": return `Default(Literal::Text(${quote(value)}))`;
    case "number": return `Default(Literal::Number(${number(value)}))`;
    case "Infinity": return `Default(Literal::Number(f64::${negative ? "NEG_" : ""}INFINITY))`;
    case "NaN": return "Default(Literal::Number(f64::NAN))";
    case "dictionary": return "Default(Literal::Empty)";
    case "sequence": return "Default(Literal::Empty)";
  }
  throw new Error(`a default of the type ${type}`);
}
const number = text => (Number.isInteger(Number(text)) ? Number(text).toFixed(1) : String(Number(text)));

// Chrome 159 converts the arguments of these constructors itself, in an order of its own: web/src/streams/strategy.rs.
const ANY = parse("interface X { attribute any x; };")[0].members[0].idlType;
const CONVERTED = ["ReadableStream", "TransformStream", "WritableStream"];

const argumentsOf = operation => list("Argument", operation.arguments.map(argument => {
  const given = argument.variadic ? "Rest" : argument.optional ? defaultOf(argument) : "Required";
  return `(${typeNumber(argument.idlType, argument.extAttrs)}, ${given})`;
}));

// The operation with the types that Chrome gives its arguments.
function retyped(home, name, operation) {
  for (const argument of operation.arguments) argument.idlType = given(`${home.name}.${name}.${argument.name}`) ?? argument.idlType;
  return operation;
}

// How an attribute reflects: HTML §2.6.1 Reflecting content attributes in IDL attributes.
function reflects(home, member) {
  const says = SAYS[`${home}.${member.name}`];
  const extAttrs = says ? parse(`${says} interface X {};`)[0].extAttrs : [];
  const has = name => attribute(member, name) ?? attribute({ extAttrs }, name);
  const plain = has("Reflect") ?? has("ReflectSetter") ?? has("ReflectURL") ?? has("ReflectNonNegative") ?? has("ReflectPositive")
    ?? has("ReflectPositiveWithFallback");
  const states = KNOWN[`${home}.${member.name}`];
  if (states) known.add(`${home}.${member.name}`);
  if (!plain && !states) return "None";
  const content = plain?.rhs?.value ?? CONTENT[member.name] ?? states?.[4] ?? member.name.toLowerCase();
  const name = quote(typeof content === "string" && content.startsWith('"') ? JSON.parse(content) : content);
  const { nullable, idlType, generic } = member.idlType;
  const byDefault = has("ReflectDefault")?.rhs.value;
  let how;
  if (states) {
    const [keywords, missing, invalid, empty] = states;
    const state = of => (of === undefined || of === null ? "None" : `Some(${quote(of)})`);
    const words = keywords.split(" ").map(quote);
    if (invalid === "") words.unshift('""');
    how = `Known(&Known { words: ${list("", words)}, missing: ${state(missing)}, invalid: ${state(invalid)}, empty: ${state(empty ?? invalid)} }, ${nullable})`;
  } else if (generic === "FrozenArray") how = "Elements";
  else if (idlType === "Element" || isHome(idlType) && idlType.endsWith("Element")) how = "Element";
  else if (idlType === "DOMTokenList") how = "Tokens";
  else if (has("ReflectURL")) how = "Url";
  else if (idlType === "boolean") how = "Boolean";
  else if (idlType === "long") how = `Long { only_natural: ${!!has("ReflectNonNegative")}, default: ${byDefault ?? (has("ReflectNonNegative") ? -1 : 0)} }`;
  else if (idlType === "unsigned long") {
    const range = has("ReflectRange")?.rhs.value.map(value => value.value);
    const positive = has("ReflectPositive") ? "Only" : has("ReflectPositiveWithFallback") ? "Fallback" : "No";
    const least = range?.[0] ?? (positive === "No" ? 0 : 1);
    how = `Unsigned { positive: Positive::${positive}, clamped: ${!!range}, least: ${least}, most: ${range?.[1] ?? 2147483647}, default: ${byDefault ?? least} }`;
  } else if (idlType === "double") how = `Double { only_positive: ${!!has("ReflectPositive")}, default: ${number(byDefault ?? 0)} }`;
  else if (nullable) how = "MaybeText";
  else how = "Text";
  return `Some(Reflect { content: ${name}, how: How::${how}, reads: ${!has("ReflectSetter")} })`;
}

const FLAGS = { CEReactions: "REACTIONS", Unscopable: "UNSCOPABLE", LegacyUnforgeable: "UNFORGEABLE", LegacyLenientThis: "LENIENT_THIS",
  SameObject: "SAME_OBJECT", NewObject: "NEW_OBJECT", SecureContext: "SECURE" };
// `hidden`: the kinds of global object in which its interface is, and it is not.
function flags(home, member, hidden) {
  const found = Object.keys(FLAGS).filter(name => attribute(member, name)).map(name => `flag::${FLAGS[name]}`);
  if (member.special === "static") found.push("flag::STATIC");
  if (home && attribute(home, "SecureContext") && !found.includes("flag::SECURE")) found.push("flag::SECURE");
  if (hidden) found.push(`flag::hidden(${hidden})`);
  return found.join(" | ") || "0";
}

const rows = [];
const declaredOf = new Map();
for (const home of homes) {
  const parts = [...declared("interface", home.name), ...declared("callback interface", home.name)];
  const mixed = all.filter(({ type, node }) => type === "includes" && node.target === home.name).map(({ node }) => node.includes);
  for (const mixin of new Set(mixed)) parts.push(...declared("interface mixin", mixin));
  const constants = [], members = new Map(), constructors = [], on = new Map();
  const put = (key, value) => {
    if (members.has(key)) throw new Error(`${home.name}.${key} is declared twice`);
    members.set(key, value);
  };
  const indexed = [];
  const everywhere = less(exposure(home), home.name);
  for (const part of parts) {
    for (const member of part.members) {
      const exposed = [part, member].filter(of => attribute(of, "Exposed")).reduce((bits, of) => bits & exposure(of), everywhere);
      const found = less(exposed, `${home.name}.${member.name}`);
      if (!found) continue;
      const bits = flags(part.partial || part.type === "interface mixin" ? part : null, member, everywhere & ~found);
      if (member.name) on.set(member.name, on.get(member.name) | found);
      switch (member.type) {
        case "const": constants.push(`(${quote(member.name)}, ${number(member.value.value)})`); break;
        case "constructor":
          if (CONVERTED.includes(home.name)) constructors.push(list("Argument", member.arguments.map(() => `(${typeNumber(ANY)}, Optional)`)));
          else constructors.push(argumentsOf(retyped(home, "constructor", member)));
          break;
        case "attribute": {
          member.idlType = given(`${home.name}.${member.name}`) ?? member.idlType;
          const forwards = attribute(member, "PutForwards");
          const set = forwards ? `Forwards(${quote(forwards.rhs.value)})` : attribute(member, "Replaceable") ? "Replaces"
            : attribute(member, "LegacyLenientSetter") ? "Nothing" : member.readonly ? "Never" : "Yes";
          put(member.name, `Member { name: ${quote(member.name)}, flags: ${bits}, what: Attribute(&[(${typeNumber(member.idlType, member.extAttrs)}, Required)], ${set}, ${reflects(part.name, member)}) }`);
          if (member.special === "stringifier") indexed.push(`stringifier: Some(${quote(member.name)})`);
          break;
        }
        case "operation": {
          if (["getter", "setter", "deleter"].includes(member.special)) {
            const by = member.arguments[0].idlType.idlType === "DOMString" ? "named" : "indexed";
            indexed.push(`${by}_${member.special}: true`);
          }
          if (member.special === "stringifier" && !member.name) { indexed.push(`stringifier: Some("")`); break; }
          if (!member.name) break;
          retyped(home, member.name, member);
          const signature = `Signature { takes: ${argumentsOf(member)}, gives: ${typeNumber(member.idlType)} }`;
          // One that is static is another than one of the same name that is not, as Response's `json`.
          const key = member.special === "static" && members.has(member.name) || members.get(member.name)?.isStatic ? ` ${member.name}` : member.name;
          const old = members.get(key);
          if (old?.signatures && old.isStatic === (member.special === "static")) old.signatures.push(signature);
          else put(key, { bits, signatures: [signature], isStatic: member.special === "static" });
          break;
        }
        case "iterable":
          indexed.push(`iterable: Some(${list("u16", member.idlType.map(type => typeNumber(type)))})`);
          break;
        // Web IDL §3.7.12: what it iterates over is each of its values, twice.
        case "setlike": {
          const of = typeNumber(member.idlType[0]);
          indexed.push(`iterable: Some(${list("u16", [of, of])})`, "is_set: true");
          const size = parse("interface X { readonly attribute unsigned long size; };")[0].members[0].idlType;
          const gives = parse("interface X { attribute boolean x; };")[0].members[0].idlType;
          put("size", `Member { name: "size", flags: 0, what: Attribute(&[(${typeNumber(size)}, Required)], Never, None) }`);
          put("has", { bits, signatures: [`Signature { takes: &[(${of}, Required)], gives: ${typeNumber(gives)} }`], isStatic: false });
          break;
        }
        // Web IDL §3.7.11 of Maplike declarations, of one that a script only reads.
        case "maplike": {
          const [key, value] = member.idlType.map(type => typeNumber(type));
          if (!member.readonly) throw new Error(`${home.name} is a map that a script writes`);
          indexed.push(`iterable: Some(${list("u16", [key, value])})`);
          const size = parse("interface X { readonly attribute unsigned long size; };")[0].members[0].idlType;
          const gives = parse("interface X { attribute boolean x; };")[0].members[0].idlType;
          put("size", `Member { name: "size", flags: 0, what: Attribute(&[(${typeNumber(size)}, Required)], Never, None) }`);
          for (const [name, type] of [["get", value], ["has", typeNumber(gives)]])
            put(name, { bits, signatures: [`Signature { takes: &[(${key}, Required)], gives: ${type} }`], isStatic: false });
          break;
        }
        // Web IDL §3.7.11: the operation `values`, which `@@asyncIterator` is too.
        case "async_iterable": {
          const gives = parse("interface X { attribute object x; };")[0].members[0].idlType;
          const signature = `Signature { takes: ${argumentsOf(member)}, gives: ${typeNumber(gives)} }`;
          put("values", { bits, signatures: [signature], isStatic: false });
          break;
        }
        default: throw new Error(`${home.name} has a ${member.type}`);
      }
    }
  }
  if (attribute(home, "LegacyOverrideBuiltIns")) indexed.push("overrides: true");
  if (attribute(home, "LegacyUnenumerableNamedProperties")) indexed.push("names_hidden: true");
  for (const name of members.keys()) if (!on.has(name.trim())) on.set(name.trim(), everywhere);
  declaredOf.set(home.name, on);
  const factory = attribute(home, "LegacyFactoryFunction");
  const made = factory ? `Some((${quote(factory.rhs.value)}, ${argumentsOf(factory)}))` : "None";
  const text = [...members].map(([name, member]) => typeof member === "string" ? member
    : `Member { name: ${quote(name.trim())}, flags: ${member.bits}, what: Operation(${list("Signature", member.signatures)}) }`);
  rows.push(`Interface {
    name: ${quote(home.name)}, parent: ${parentOf(home) ? `Some(Home::${parentOf(home)})` : "None"}, is_callback: ${home.type === "callback interface"}, is_nameless: ${!!attribute(home, "LegacyNoInterfaceObject")}, exposed: ${everywhere}, is_secure: ${!!attribute(home, "SecureContext")}, is_global: ${!!attribute(home, "Global")},
    constructors: ${list("", constructors)}, factory: ${made},
    constants: ${list("", constants)},
    special: Special { ${[...new Set(indexed), "..Special::NONE"].join(", ")} },
    members: &[\n${text.map(row => `        ${row},\n`).join("")}    ],
}`);
}
// Dictionaries that the standard converts an object to in an algorithm, and no member takes.
for (const name of ["UnderlyingSource"]) typeNumber(parse(`interface X { attribute ${name} x; };`)[0].members[0].idlType);
for (const name of Object.keys(KNOWN)) if (!known.has(name) && !lacks.has(name)) throw new Error(`no interface has the enumerated attribute ${name}`);

if (asked >= 0) {
  const says = `
    const names = of => Reflect.ownKeys(of).filter(name => typeof name === "string");
    const answer = ${JSON.stringify(homes.map(home => home.name))}.map(name => {
      if (!(name in self)) return null;
      const instance = { Window: self, DedicatedWorkerGlobalScope: self, SharedWorkerGlobalScope: self, ServiceWorkerGlobalScope: self, Location: self.location, Document: self.document }[name];
      const event = self[name].prototype instanceof Event || name === "Event";
      return [self[name].prototype, instance, event && new Event("x")].filter(Boolean).flatMap(names)
        .concat(names(self[name]).filter(name => !["length", "name", "prototype", "arguments", "caller"].includes(name)));
    });`;
  const missing = [];
  const answers = await ask(process.argv[asked + 1], `
    ${says}
    const at = says => URL.createObjectURL(new Blob([\`{${says}; \${says} }\`]));
    const worker = new Worker(at("postMessage(answer);")), { port } = new SharedWorker(at("onconnect = event => event.source.postMessage(answer);"));
    const hears = of => new Promise(resolve => { of.onmessage = event => resolve(event.data); });
    const { serviceWorker: container } = navigator, heard = [worker, port, container].map(hears);
    await container.register("/worker.js");
    (await container.ready).active.postMessage(0);
    return [answer, ...await Promise.all(heard)];`,
    undefined, { "/worker.js": `{${says}; onmessage = event => event.source.postMessage(answer); }` });
  for (const [i, before] of LACKS.entries()) homes.forEach((home, at) => {
    const bit = 1 << i, all = exposure(home), answer = answers[i][at];
    if (!(all & bit)) return answer && console.log(`${before}${home.name} is there`);
    if (!answer) return attribute(home, "LegacyNoInterfaceObject") || missing.push(before + home.name);
    const has = new Set(answer), here = [...declaredOf.get(home.name)];
    missing.push(...here.filter(([name, on]) => on & bit && !has.has(name)).map(([name]) => `${before}${home.name}.${name}`));
    const known = new Set(here.filter(([, on]) => on & bit).map(([name]) => name));
    const more = answer.filter(name => !known.has(name) && name !== "constructor");
    if (more.length && !attribute(home, "Global")) console.log(`${before}${home.name} has beside the files: ${[...new Set(more)].join(" ")}`);
  });
  const version = execFileSync(process.argv[asked + 1], ["--version"], { encoding: "utf8" }).trim();
  writeFileSync(here("lacks.txt"), `# What ${version} lacks of the Web IDL files: written by idl.mjs --ask.\n${missing.sort().join("\n")}\n`);
  console.log(`Chrome lacks ${missing.length} interfaces and members`);
  process.exit(0);
}

const byName = ([a], [b]) => (a < b ? -1 : 1);
const sorted = [...types].sort(([, a], [, b]) => (a < b ? -1 : 1));
const written = `//! Written by idl.mjs from the Web IDL files of @webref/idl ${JSON.parse(readFileSync(new URL("../../package.json", import.meta.url))).devDependencies["@webref/idl"]}: not to be changed by hand.

#[rustfmt::skip]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u16)]
pub enum Home {
${homes.map(home => `    ${home.name},\n`).join("")}}

#[rustfmt::skip]
pub const HOMES: &[Home] = &[
${homes.map(home => `    Home::${home.name},\n`).join("")}];

#[rustfmt::skip]
mod rows {
use super::Home;
use crate::{*, Given::*, Set::*, TextKind::*, Integers::*, Type::*, What::*};

/// The names of the types, in the order of \`TYPES\`.
#[allow(clippy::upper_case_acronyms)]
#[repr(u16)]
pub enum T {
${sorted.map(([, name]) => `    ${name},\n`).join("")}}

pub static TYPES: &[Type] = &[
${sorted.map(([type]) => `    ${type},\n`).join("")}];

${[...dictionaries].sort(byName).map(([, text]) => text).join("")}
pub static INTERFACES: &[Interface] = &[
${rows.join(",\n")}];
}
pub use rows::{INTERFACES, T, TYPES};
`;
if (process.argv.includes("--check")) {
  const same = existsSync(FILE) && readFileSync(FILE, "utf8") === written;
  console.log(same ? "src/table.rs is what the Web IDL files say" : "src/table.rs is not what the Web IDL files say: run idl.mjs");
  process.exit(same ? 0 : 1);
}
writeFileSync(FILE, written);
console.log(`${homes.length} interfaces, ${dictionaries.size} dictionaries, ${types.size} types, ${written.length} bytes`);
