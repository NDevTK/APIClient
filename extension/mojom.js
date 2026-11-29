/* mojom.js — THE INTERFACE DEFINITIONS. This is the `.mojom` file: the one description of what may cross a
 * process boundary here, loaded by EVERY realm that speaks the transport (the offscreen document, the browser
 * process's Worker), because an interface only exists if both ends agree on it. Chromium splits exactly here —
 * `mojo/public/js/bindings.js` is the machinery (extension/mojo.js) and a generated `*.mojom.js` is the
 * description — and the split is what stops a capability from being a pair of hand-written switch arms that
 * drift.
 *
 * WHY EVERY PARAMETER CARRIES A `why`. It is not a comment: mojo.js's validator PRINTS it when the value is
 * wrong. Both superseded transports held a `checkHeaderFacts` whose real content was these sentences — that an
 * absent `Content-Type` is §5.1's undefined supplied type and says so with null, never with "" — written once
 * per side and free to drift. Here the sentence lives with the DECLARATION, so both ends print the same one and
 * neither can hold a different rule.
 *
 * THE PROCESS TOPOLOGY THESE TWO DESCRIBE, and it is the one the platform forces rather than one chosen:
 *
 *   • The OFFSCREEN DOCUMENT is the BROWSER PROCESS. It owns what a browser process owns — the network
 *     chokepoint (`lib/safe-fetch.js`), the routing between instances, and the renderer REGISTRY that decides
 *     which renderers exist and mints their routing ids (`extension/render-process-host.js`, Chromium's
 *     `RenderProcessHost`). It is the one fully-trusted zone (SECURITY.md), it is the only zone that can
 *     create a frame, and it is JAVASCRIPT deliberately: it arbitrates between renderers of DIFFERENT
 *     ORIGINS, so a memory-corruption bug in it would be a cross-origin boundary failure.
 *   • A RENDERER is `extension/renderer.html` in an `<iframe sandbox="allow-scripts">` with no
 *     `allow-same-origin`, so its origin is unique and opaque and Site Isolation may put it in its own OS
 *     process. It runs the untrusted bundle; `content.mojom.Renderer` is what it may be asked, and
 *     `storage.mojom.SpillStore` (its disk tier) is the one thing it may ask this zone.
 * There is exactly one process boundary here, and every interface below crosses it. Three more stood
 * in this file — `network.mojom.ContentSniffer`, `content.mojom.RendererHost` and `content.mojom.Zygote` —
 * describing a dedicated Worker that held §7/CORB and the renderer registry in WASM and ordered the offscreen
 * back to materialize each frame. The offscreen WROTE that Worker's program, so it was never a trust boundary;
 * type sniffing is `safeFetch`'s again (CLAUDE.md §Architecture) and the registry is a `Map` in this realm, and
 * a mojom that declared a boundary between a component and its only caller is a description of a topology that
 * does not exist. A pipe is a PROCESS boundary or it is ceremony.
 *
 * AND `content.mojom.ChildProcess` IS THE RENDERER'S, ASKED OF IT AS A PROCESS RATHER THAN AS AN ABI. "How
 * much IPC does that process have open" is a question about a PROCESS, so it does not belong on an interface
 * that happens to carry the engine entries — which is also why it survived the deletion of the second child
 * that used to answer it identically.
 */
(function (g) {
  "use strict";

  DCHECK(!!g.mojo && typeof g.mojo.defineInterface === "function",
         "extension/mojo.js is not loaded in this realm — the IDL is validated as it is declared, so a mojom " +
         "file that loads first would install interfaces nothing ever checked");

  /* ── THREE INTERFACES STOOD HERE AND ALL THREE ARE DELETED, WHICH IS ONE RULING APPLIED TWICE.
     `network.mojom.ContentSniffer` declared `CheckCorb` and `ClassifyResource` over that program's MIME
     Sniffing, CORB, JSON-sniff, nosniff and resource-kind units; `content.mojom.RendererHost` declared the
     renderer REGISTRY over its registry unit; `content.mojom.Zygote` was the
     offscreen's half of the fork order those two needed, because the program holding them was a dedicated
     Worker and a dedicated Worker's global has no `document` to create a frame with.
     CLAUDE.md §Architecture settles the first: "TYPE SNIFFING STAYS IN JAVASCRIPT, in `safeFetch`, where
     SECURITY.md puts it" — the trusted zone READ the bytes, it answers once, and it STAMPS what it decided
     onto the reply record (`computedType`) so the renderer is told rather than left to derive a second answer.
     The same test settles the second: what belongs in the engine is what a FLOW needs mid-execution, whose
     answer must fork and park with the flow, and a `Map` from an agent cluster key to an integer forks with
     nothing and parks with nothing. It is `extension/render-process-host.js` — and the component whose whole
     job is to arbitrate between renderers of different ORIGINS is the one that most needs to be memory-safe.
     AND THE THIRD GOES BECAUSE THE OTHER TWO DID. A zygote exists to obey a process that cannot create a
     frame; with nothing left in that process, `Zygote` and `RendererHost` were a pipe between a component and
     its only caller, in one realm, on one thread — three thread hops per renderer, an admission decision that
     could suspend between its check and its write, and a MessagePort detached and re-adopted so that "the
     endpoint travelled through the deciding process" would be a true sentence. An interface exists only if
     both ends agree on it, and there are no longer two ends. */

  /* ────────────────────────────────────────────────────────────────────────────────────────────────────────
     THE RENDERER — the engine ABI, TYPED. This is the channel that carries nearly all of this extension's IPC
     and the only one whose peer SECURITY.md calls UNTRUSTED: the renderer EXECUTES the attacker's bundle. Until
     this interface existed it was also the only channel with no declared types at all — a generic envelope
     (`{fn, ret, args, bodies}`) relayed twenty ABI entries of varying shapes and every reply was parsed by hand
     in renderer-host.js, while the validator guarded the TRUSTED worker. That was backwards, and this is the
     correction: the validator now stands on the boundary the threat is on, and a record that does not match a
     declared type kills the CONNECTION (Mojo's ReportBadMessage) rather than being handed to a call.
     THE PARAMETER TYPES ARE FACTS, NOT CHOICES. Every one is read off `engine/host/main.c`'s own `QJS_EXPORT`
     body — `qjs_result` returns a C `const char *`, `qjs_bundle_id` an `unsigned` the wasm hands back as an i32,
     `qjs_provide` a `(const char *body, unsigned body_len)` PAIR — and `engine/build.mjs`'s QJS_ABI is the
     authoritative list of which entries exist. AN ORDINAL IS A METHOD'S IDENTITY ON THE WIRE AND NOTHING ELSE:
     it is APPENDED and never reused (the ordinal-8 hole below says the same thing from the deletion side), so
     it is not a position in that list and must not be read as one. This said "the ORDINALS are that list's
     order" while `Unload` — third in QJS_ABI — had already been appended at 21, which is the shape of sentence
     that is true when written and wrong at the next addition; what is CHECKED is the SET, in `build.mjs`'s
     `abiCheck` and in `fieldgate.mjs`'s entry/export/binding/method diff, and neither asks about order.
     ONE INTERFACE FOR ALL OF THEM, WHICH IS AN ORDERING DECISION AND NOT A FILING ONE. Mojo orders messages
     within a pipe and across none; `Load`, `Begin` and `Step` may not overtake the call before them — the C
     entries assert that, on `g_ctx`, the pending load and `g_begun` — so the sequence stays ordered by being
     one interface rather than by a rule somebody remembers.
     WHY THE DOCUMENT IS `array<uint8>` AND NOT THE TWO SHAPES IT REPLACES. The old envelope carried a document
     EITHER as a JS string (a content script fetched the top document in the PAGE'S own realm and shipped its
     characters — a second, unpoliced document-load transport, since deleted) OR as bytes (a child navigable's
     document off safeFetch), and the untrusted frame ran a UTF-8 encode on the first. `qjs_init` takes ONE
     thing — a byte sequence and its LENGTH — so the wire says one thing and the encode happens once, in the
     zone that already holds the characters. The LENGTH is what makes `array<uint8>` the honest declaration
     rather than a spelling of a C string: a document may contain a 0x00 (HTML §13.2.3.5 "Preprocessing the
     input stream" defines its handling rather than forbidding it), and both zones used to assert that away —
     the wire carried the count and the C entry threw it out for a `strlen`.
     NO PARAMETER IS TRANSFERRED, and that is now a property of the TYPE rather than a caveat at a call site.
     mojo.js builds the transfer list from the declared types — that is what makes `handle<message_pipe>` a real
     pipe pass — and Mojo's `array<uint8>` is a COPIED byte sequence; the type for bytes that MOVE is
     `mojo_base.mojom.BigBuffer`, a different declaration. So "transfer this body" is not a flag on a call, it
     is a second byte type, and the ownership answer differs per parameter: `Init`'s document is ALSO retained
     by bridge.js as the cold recipe it writes to IndexedDB, so moving it would leave the cross-session frontier
     holding a page that parses to nothing, while `Provide`'s body is minted by safeFetch per call and has no
     second reference. One type declared for both would make one spelling mean two ownerships with nothing on
     the wire to tell them apart, which is the failure a validator exists to prevent.
     ──────────────────────────────────────────────────────────────────────────────────────────────────────── */

  /* THE ONE FACT EVERY REPLY CARRIES, declared ONCE and referenced by every method: a shared record cannot
     drift, twenty hand-copied ones can. It is a fact about the PROCESS rather
     than about any method — an ABI call is the only thing that can grow a wasm linear memory, so the moment a
     call answers is exactly the moment the number changed, and no extra round trip could be fresher. That is
     also why it is not a method of its own: a poll would report the memory as of the poll, which is a different
     instant from the one the caller is ranking against.
     IT IS A `double` AND NOT AN `int32`: a working set is a byte count that may pass 2^31 (a 4 GiB wasm memory
     is representable and an int32 would wrap it negative), and `uint64` would be a BigInt this transport does
     not carry. A double holds every integer to 2^53 exactly, and WASM memory is a whole number of 64 KiB pages,
     which bridge.js asserts where it reads it. */
  var WORKING_SET = { name: "workingSetBytes", type: "double",
    why: "HEAPU8.length — the view over this instance's ENTIRE linear memory, the one input to the trusted " +
         "zone's Level-1 RAM floor and the one fact it cannot read for itself: there is no Module in the " +
         "offscreen's realm any more, which is the whole point of the boundary. An absent one would read as " +
         "\"this instance occupies no memory\", which admits another engine against RAM already spent" };

  /* THE ARGUMENTS THAT ROOT OR JOIN A DOCUMENT. `Init` and `Join` take the identical list because
     main.c's two entries have byte-identical C signatures, and they are a shared record for that reason rather
     than for brevity: it is ONE contract taken by two operations (root this agent at a document / add a
     document to the agent already running), so a change to what a document arrives with must reach both. */
  /* ── AND EVERY PARAMETER OF THIS INTERFACE ALSO STATES ITS OWNERSHIP, WHICH THE TYPE CANNOT.
     This interface's peer is a wasm module, so a caller does not merely serialize a parameter — it ALLOCATES
     one in that module's linear memory and hands over a pointer. Whether the C entry KEEPS that pointer past
     the call is a fact about `engine/host/main.c` and not about the wire, no declared type carries it, and it
     is the difference between a live document and a use-after-free in one direction and a per-document LEAK in
     the other. So it is declared here, once, beside the type: `mojo.js`'s `abiPlacement` reads it and every
     caller of the ABI asks that one function. It used to be a hand-aligned array per caller, and inferred from
     NULLABILITY where it was checked at all — which is a different fact wearing the answer's shape.
     `false` IS THE POSITIVE STATEMENT AND IT IS THE ONE THAT NEEDS EVIDENCE: a caller that does not know must
     not free, so a `false` is a claim that the entry COPIES, and every one below is stated with the sink in
     `engine/host/main.c`'s call graph that does the copying — named where the parameter is declared, so the
     next reader can grep the claim instead of trusting it. `true` is the parameter whose copy the entry is
     still reading after it returns, and there is exactly one.
     FOUR OF THESE SAID `RETAINED` BEFORE THE CLAIM WAS CHECKED, and all four copy: the address, the document
     name, the header field lines and the top-level creation URL. The sentence asserting otherwise lived in
     `renderer.html` beside a hand-kept COUNT of how many pointers the entry keeps — which is the shape this
     declaration exists to make unnecessary, and the shape that was wrong for as long as nobody re-read it. */
  var DOCUMENT = { name: "document", type: "array<uint8>", retained: true,
    why: "the document's BYTES, which is what qjs_init/qjs_join take (a pointer and a LENGTH — a document " +
         "may contain a 0x00 and the tokenizer has a rule for it per state) and what HTML §13.2.3.2's " +
         "encoding sniffing is defined over — the algorithm the engine owes, and this zone owes it the bytes " +
         "for. A string here is a zone that ran a decode it does not own. RETAINED, and it is the only " +
         "parameter of this interface that is: the entry does not copy these bytes, it hands the pointer to " +
         "the load that fills the parser's input byte stream (core/loader/html_document.c holds `html` and an " +
         "offset and reads through it across the fills the load is cut into), so the caller's block is what " +
         "the parse is reading and freeing it after the call is a document being tokenized out of freed memory" };
  var DOCUMENT_URL = { name: "url", type: "string", retained: false,
    why: "§4.4's document ADDRESS and not its origin: the engine derives the origin from the address itself " +
         "(§4.7's serialization, its own url.c), so the principal and the address are one fact from one place. " +
         "Handing over a bare origin made every relative URL a bundle built resolve against the site root. " +
         "NOT retained: every sink in qjs_init/qjs_join copies or consumes it within the call — url_parse " +
         "builds a record it frees, policy_container_determine_navigation_params does the same, and the " +
         "document install interns its own address (core/dom/document.c's doc_addr_intern) while " +
         "window_install only parses it. The `origin` argument travelling those same two calls is a heap " +
         "string the entry itself FREES on the way out, which is the structural half of the same measurement" };
  var DOCUMENT_ID = { name: "docId", type: "string", retained: false,
    why: "the name this document is known by inside the agent — the key qjs_route and the notice stream name a " +
         "target document with. It is minted by the trusted zone for a root and by the ENGINE for a child it " +
         "creates (`<parent>.<k>`), which SECURITY.md permits precisely because it is only a name. NOT " +
         "retained: its one sink is world_doc_intern (solver/world.c), which either matches a name the " +
         "registry already holds or strdup's its own copy — the same sink, and therefore the same ownership, " +
         "as the Unload parameter this record is shared with. Two entries taking one contract may not disagree " +
         "about who owns its bytes, and while this said RETAINED and Unload's said transient they did" };
  var DOCUMENT_HEADERS = { name: "headers", type: "string", retained: false,
    why: "the response's HEADER FIELD LINES verbatim, which is what HTML §7.1.7 \"Policy containers\"' " +
         "create-a-policy-container-from-a-fetch-response is run over. The empty string is the positive " +
         "statement that this document had no response at all (an about:blank, a §7.4 load that did not " +
         "load), which differs from a response carrying no headers. NOT retained: its one sink is " +
         "header_list_parse_field_lines (core/fetch/headers.c), which mallocs both halves of every field line " +
         "it reads, and the list built out of them is freed inside the same entry" };
  /* THE CREATOR'S POLICY CONTAINER, WHICH IS TWO PARAMETERS BECAUSE CSP §2.2 MAKES IT TWO THINGS. It is
     declared beside `headers` and never inside it: HTML §7.3.2.1 "Creating browsing contexts" sets a
     created Document's policy container to "a clone of creator's policy container", and a clone is not a
     response header. Relaying it as one is what this pair replaces, and the half that could not be relayed is
     the whole defect — CSP §2.2 "Policies" makes a CSP list "a struct consisting of policies (a list of
     policies) and a self-origin (an origin which is used when matching the 'self' keyword)", and §2.2.2
     "Parse response's Content Security Policies" fixes that self-origin to "response's URL's origin". So a
     policy delivered as a header is a policy whose `'self'` names the RECEIVING document, which for an
     inherited list is wrong in both directions at once.
     NEITHER IS RETAINED, and the sinks say so: the container constructor strdup's the policy text
     (core/frame/policy_container.c's policy_container_new, whose CSP parse then runs over ITS copy) and the
     self-origin is parsed into an Origin during the call. */
  var INHERITED_CSP = { name: "inheritedCsp", type: "string", retained: false,
    why: "the serialized CSP list of HTML §7.1.7's CLONE of the creator's policy container, for a document " +
         "another instance's `navigable.create` announced. The empty string is a list with no policies, which " +
         "is NOT the same statement as 'no creator' — that one is made by the self-origin beside it" };
  var INHERITED_CSP_REPORT_ONLY = { name: "inheritedCspReportOnly", type: "string", retained: false,
    why: "the report policies of that same inherited CSP list (CSP §2.2's disposition \"report\", from " +
         "`Content-Security-Policy-Report-Only`), which the clone moves with the enforce ones. The empty " +
         "string is a list with no report policies" };
  var INHERITED_CSP_SELF_ORIGIN = { name: "inheritedCspSelfOrigin", type: "string", retained: false,
    why: "CSP §2.2's SELF-ORIGIN of that inherited list — the CREATOR's origin, serialized, which §6.7.2.8 " +
         "\"Does url match expression in origin with redirect count?\" is what reads. It cannot be recovered " +
         "from the policy bytes (§2.2.2 states it from outside them) and the receiving instance cannot derive " +
         "it (its own address is the wrong answer by construction), so it crosses or `script-src 'self'` on " +
         "the creator permits the child's origin and refuses the creator's. AND IT IS THE FIELD THAT SAYS " +
         "WHETHER THERE IS A CREATOR AT ALL: §2.2 gives every CSP list a self-origin, so an empty one is a " +
         "Document with no creator (a root document, a rehydrated recipe, §7.3.2.3's swapped-to context) " +
         "while a non-empty one beside an empty policy is a real creator holding no policies. The engine " +
         "distinguishes them because a Document merges CSP §3.3's `<meta>` policies into that SAME list under " +
         "that SAME self-origin, so a `data:` child's `<meta>` policy resolves `'self'` differently in the " +
         "two cases" };
  /* HTML §7.1.4 "Cross-origin embedder policies"' EMBEDDER POLICY — the ITEM of that same §7.1.7 container,
     which travels as four fields because §7.1.4 makes a policy "a value, a reporting endpoint string, a report
     only value, and a report only reporting endpoint string" and §7.1.7's clone-a-policy-container moves every
     one of them ("set clone's embedder policy to a COPY of policyContainer's embedder policy").
     IT IS NOT A RESPONSE HEADER AND CANNOT BE RELAYED AS ONE, for the reason the CSP list beside it cannot: the
     item belongs to the CREATOR's response, and the child's own response is where a header would be read. A
     child provisioned without it is created claiming `unsafe-none` for a creator that opted into cross-origin
     isolation — an inheritance silently deleted, with no header anywhere on the child's side to disagree with.
     THE VALUES ARE §7.1.4's OWN TOKENS AND THIS ZONE DOES NOT INTERPRET THEM. The emitting engine writes
     `unsafe-none`/`require-corp`/`credentialless` onto its `navigable.create` notice and this relays the bytes;
     the receiving engine is the only party that turns one back into a value, and it CRASHES on a token naming
     none of the three rather than reading it as the default.
     NONE OF THE FOUR IS RETAINED: §7.1.7's clone is core/frame/embedder_policy.c's embedder_policy_adopt, which
     copies both of the section's endpoint strings into the item it builds. */
  var INHERITED_COEP = { name: "inheritedCoep", type: "string", retained: false,
    why: "§7.1.4's embedder policy VALUE of that inherited container, as one of the section's three token " +
         "strings. There is no empty spelling: a container that exists has an embedder policy, initially a " +
         "new one, so the absence of a creator is still said by the self-origin above and this field always " +
         "names a policy" };
  var INHERITED_COEP_ENDPOINT = { name: "inheritedCoepEndpoint", type: "string", retained: false,
    why: "§7.1.4's reporting endpoint of that policy — the `report-to` parameter of the creator's header, " +
         "whose absence §7.1.4 spells as the EMPTY STRING and never as null" };
  var INHERITED_COEP_REPORT_ONLY = { name: "inheritedCoepReportOnly", type: "string", retained: false,
    why: "§7.1.4's REPORT ONLY value of that policy, from the creator's " +
         "`Cross-Origin-Embedder-Policy-Report-Only`. It is a separate item because §7.1.4.2's embedder " +
         "policy checks reads it separately — its report-only arm fires where the parent's report-only value " +
         "is compatible with cross-origin isolation and the response's value is not" };
  var INHERITED_COEP_REPORT_ONLY_ENDPOINT = { name: "inheritedCoepReportOnlyEndpoint", type: "string", retained: false,
    why: "§7.1.4's report only reporting endpoint of that policy. It is carried even though §7.1.4's own " +
         "obtain never writes it — BOTH of its branches set `policy's endpoint`, which is the section's own " +
         "text — because the item exists and a serialization that dropped an item is the defect this whole " +
         "record is shaped to prevent" };
  /* HTML §7.1.7's REFERRER POLICY item of that same container: "Set clone's referrer policy to
     policyContainer's referrer policy". It is the creator's, and the child's own response cannot state it, so
     a child provisioned without it sends the referrers its creator's policy strips. The emitting engine
     writes it onto its `navigable.create` notice and this zone relays it; the receiving engine crashes on a
     value that is no Referrer Policy §3 policy. */
  var INHERITED_REFERRER_POLICY = { name: "inheritedReferrerPolicy", type: "string", retained: false,
    why: "§7.1.7's referrer policy of that inherited container, as a Referrer Policy §3 token or the empty " +
         "string, which Referrer Policy §3.9 \"The empty string\" makes a value of its own. A container with no creator states the container's " +
         "initial value, the default referrer policy; the absence of a creator is said by the self-origin " +
         "above. NOT retained: policy_container_new strdup's it" };

  /* HTML §7.3.1.3 "Child navigables"' PARENT NAVIGABLE of the navigable this document is rooted in — NOT an
     item of the policy container above it, and the distinction is the whole reason it is its own parameter: a
     §7.1.7 container is five POLICIES and says nothing about a frame tree. §7.3.1.3 defines the term over the
     link ("a navigable 'is a child navigable', which means that its parent is non-null"), so a renderer told
     nothing here is not missing a field, it is being told it is a TOP-LEVEL TRAVERSABLE.
     THAT IS THE COMMON CASE AND IT WAS SILENTLY WRONG. SECURITY.md makes a cross-origin document a separate
     INSTANCE, so a cross-origin `<iframe>` — the frame a security tool cares about most — is the ROOT of its
     own renderer, and a root with no parent answers §7.1.4.2 step 1, §7.2.2.4's `parent`/`top` and §7.5.9's
     subtree walk with four plausible facts about a page that does not exist. None of them crashes.
     IT CROSSES AS THE ENGINE'S OWN NAVIGABLE IDENTITY and never as a document name: the receiving instance
     holds no proxy for that navigable, and minting one needs its origin, name, parent and opener. This zone
     RELAYS the bytes off the emitting engine's `navigable.create` notice and reads none of them — the receiving
     engine is the only party that decodes one, and it crashes on a record it cannot parse. `u` is that
     grammar's undefined and is the positive statement that there is no parent. */
  var PARENT_NAVIGABLE = { name: "parentNavigable", type: "string", retained: false,
    why: "§7.3.1.3's parent navigable of this document's navigable, as core/frame/remote_object.h's identity " +
         "record, or `u` for a top-level traversable. There is no empty spelling: a navigable either has a " +
         "parent or is a top-level traversable, and both are facts a host states. NOT retained: navigable_root " +
         "decodes it into a WindowProxy during the call (remote_object_decode) and keeps no pointer into these " +
         "bytes" };

  /* HTML §7.2.2.4's OPENER OF THAT SAME NAVIGABLE, in the parent's grammar. An auxiliary navigable opened without
     `noopener` is created given its opener's browsing context (§7.3.1.7), which lives in the creating instance,
     so it crosses as an identity the receiver mints a proxy from, exactly as the parent does. `N` is that
     grammar's null. */
  var OPENER_NAVIGABLE = { name: "openerNavigable", type: "string", retained: false,
    why: "§7.2.2.4's opener of this document's navigable, as core/frame/remote_object.h's identity record, or " +
         "`N` for none. A child navigable has a parent and no opener; an auxiliary one has an opener and no " +
         "parent, and navigable_root_opener asserts the pair. NOT retained: it is decoded into a WindowProxy " +
         "during the call" };

  /* HTML §7.3.1.3's OTHER LINK FOR THAT SAME NAVIGABLE — its CONTAINER, which is the element whose content
     navigable it is. It is its own parameter for the parent's reason and not as a second spelling of it: a
     navigable has BOTH links or neither, and what each carries is different in kind. A parent crosses as an
     IDENTITY the receiver can mint a proxy from; a container CANNOT cross at all, because it is an ELEMENT in
     the creating renderer's tree and a member whose value is an object does not cross an instance boundary.
     SO WHAT CROSSES IS WHAT IT ANSWERED. Permissions Policy §9.5 is "given null or an element (container) and
     an origin (origin)", and both of those belong to the creator — it holds the `<iframe>` and it computed the
     child's origin — so §9.5 runs ONCE there and this parameter is its RESULT: §4.3 "Inherited policies"'s
     inherited policy, one `<token>=<Enabled|Disabled>` pair per §4.1 "Policy-controlled Features" feature.
     (§4.2 IS "Policies" AND STOOD HERE, WHICH IS THE FAILURE MODE OF A NUMBER WITHOUT ITS TITLE: it reads as
     authoritative and sends the next reader one section short of the term the sentence is about.)
     `null` is that grammar's own word for "there
     is no container", which is what an AUXILIARY navigable (§7.3.1.7 step 8 creates one out of a target name,
     with no element anywhere in the algorithm) and a root document with no embedder both state.
     WITHOUT IT the renderer took §9.7 step 1 — "if container is null, return `Enabled`" — for a navigable that
     HAS a container, which grants a cross-origin child every supported feature its embedder was never asked
     about, `cross-origin-isolated` among them. This zone RELAYS the bytes and reads none of them. */
  var CONTAINER_POLICY = { name: "containerPolicy", type: "string", retained: false,
    why: "Permissions Policy §9.5's result for this document's navigable, computed by the instance that holds " +
         "its §7.3.1.3 container element, or `null` for a navigable nothing presents. There is no empty " +
         "spelling: a navigable either has a container or does not, and both are facts a host states. NOT " +
         "retained: window_proxy_set_remote_container proxy_strdup's it" };

  /* HTML §3.1.3 "Ancestor origins"' INTERNAL ANCESTOR ORIGIN OBJECTS LIST for this document — a THIRD
     statement about the same navigable and not a field of either above it, because it is a THIRD algorithm
     over a set of inputs neither of them carries. §3.1.3's steps read the PARENT DOCUMENT's own recorded list
     (step 5), that Document's ORIGIN RECORD (steps 9 and 10) and the CONTAINER ELEMENT (step 6). The parent
     parameter beside it crosses a navigable IDENTITY, which names a navigable and says nothing about any
     Document's recorded ancestry; the container parameter crosses §9.5's answer, a different algorithm that
     happens to read two of the same things.
     AND THE ORIGIN RECORD IS WHY THE RESULT CROSSES RATHER THAN THE INPUTS, which is the half a reader is
     likeliest to argue with. Step 10 asks whether an ancestor "is same origin with parentDoc's origin", and
     HTML §7.1.1 decides an opaque origin by IDENTITY — "an internal value … for which the only meaningful
     operation is testing for equality" — while EVERY opaque origin serializes to the same three bytes `null`.
     A renderer handed the creator's list plus the parent's serialized origin would therefore mask an entry
     that is not the parent's the moment the parent is itself opaque, and that is not a corner case on this
     route: a `data:` document is in its own instance BECAUSE its origin is opaque and an opaque origin is same
     origin with nothing. So the creating renderer runs §3.1.3 once, where all three inputs are, and this
     parameter is its RESULT. The container element could not have crossed in any case — a member whose value
     is an OBJECT does not cross an instance boundary.
     WITHOUT IT the renderer installs §3.1.3's EMPTY list, which is not an absence but the positive claim that
     this Document is at the TOP of its own tree. `location.ancestorOrigins` then answers `[]` for a
     cross-origin frame, and nothing anywhere disagrees — the member exists precisely to report a tree the
     reading page cannot otherwise see. This zone RELAYS the bytes off the emitting renderer's
     `navigable.create` notice and reads none of them. */
  /* HTML §7.1.5 "Sandboxing"'s CREATION SANDBOXING FLAG SET for this document's navigable — a FOURTH
     statement about that navigable, and the reason it is its own parameter rather than a field of the
     container above is that §7.1.7's policy container does not contain one. That section gives a container a
     CSP list, an embedder policy, a referrer policy and two integrity policies, and HTML §7.3.2.1 sets the
     container and the flag set in DIFFERENT STEPS from DIFFERENT ALGORITHMS ("let sandboxFlags be the result
     of determining the creation sandboxing flags given browsingContext and embedder" against "set document's
     policy container to a clone of creator's policy container"). Five sites in this tree once said otherwise.
     §7.1.5's ALGORITHM READS TWO THINGS AND THE RECEIVING RENDERER HOLDS NEITHER: "if embedder is an element,
     then the flags set on embedder's iframe sandboxing flag set" and "…on embedder's node document's active
     sandboxing flag set". The first is an `<iframe sandbox>` ELEMENT in the CREATING renderer's tree — and a
     member whose value is an object does not cross an instance boundary at all — and the second is that
     document's own set. So the algorithm runs ONCE where its arguments are and this parameter is its RESULT.
     IT IS WHAT §7.4.2.1's SNAPSHOT ANSWERS WITH. "To snapshot target snapshot params given a navigable
     targetNavigable, return a new target snapshot params with: sandboxing flags — the result of determining
     the creation sandboxing flags given targetNavigable's active browsing context and targetNavigable's
     container", and §7.4.2.2 makes finalSandboxFlags "the union of targetSnapshotParams's sandboxing flags and
     policyContainer's CSP list's CSP-derived sandboxing flags". The receiving renderer computes the second
     half off the response it loads; the first can only arrive here.
     WITHOUT IT the renderer took the EMPTY set, which is not an absence but the positive claim that nothing
     about this frame is sandboxed — so a cross-origin `<iframe sandbox>` ran its scripts, submitted its forms
     and relaxed `document.domain`, none of which its embedder's markup permits. And the sandboxed case is not
     a corner on this route, it IS the route: the sandboxed origin flag makes the child's origin opaque, an
     opaque origin is same origin with nothing, so §7.1.1 puts every such child in its own agent cluster and
     therefore in its own renderer.
     THE MEMBERS ARE COMMA-SEPARATED AND THAT IS NOT ARBITRARY. §7.1.5's flag names CONTAIN SPACES, so the
     SPACE that joins the ancestor origins above cannot delimit this one; the record it is relayed off splits
     on TAB; and no flag name holds a comma. This zone RELAYS the bytes and reads none of them. */
  var CREATION_SANDBOX_FLAGS = { name: "creationSandboxFlags", type: "string", retained: false,
    why: "HTML §7.1.5's creation sandboxing flag set for this document's navigable, computed by the renderer " +
         "that holds its embedder element and serialized as that section's own flag names joined by COMMA " +
         "(the names contain SPACES, so space cannot delimit them), or `none` for a navigable with no flags. " +
         "There is no empty spelling: a navigable either carries flags or carries none, and both are facts a " +
         "host states. NOT retained: main.c parses it into a SandboxFlags word within the call and keeps no " +
         "pointer into these bytes" };

  var ARRIVAL = { name: "arrival", type: "string", retained: false,
    why: "how this document was reached, as engine.h's arrival word `<provenance>,<drive mark>,<witness mark>`: " +
         "the trusted zone's reach grade for the navigation that produced it and that navigation's two marks. " +
         "Every timeline of the document starts with them (solver/engine.h's engine_set_arrival), so what it " +
         "learns carries the fork. The engine CHECKs the word. NOT retained: it is read within the call" };

  var ANCESTOR_ORIGINS = { name: "ancestorOrigins", type: "string", retained: false,
    why: "HTML §3.1.3's internal ancestor origin objects list for this document, composed by the renderer that " +
         "holds its ancestors and serialized as §7.1.1 origin serializations joined by SPACE (URL §3.2 \"Host " +
         "miscellaneous\" makes SPACE a forbidden host code point, so no entry can contain one), or `none` for " +
         "a document with no container document. There is no empty spelling: a document either has ancestors " +
         "or is the top of its tree, and both are facts a host states. NOT retained: " +
         "window_proxy_set_remote_ancestor_origins proxy_strdup's it" };

  var FRAME_OWNER = { name: "frameOwner", type: "string", retained: false,
    why: "HTML §15.3.2's container frame element margins for this document's navigable, parsed by the renderer " +
         "that holds its container element: `marginheight` then `marginwidth`, each the digit run §15.2's " +
         "pixel length mapping parses or `-`, joined by a comma, and `-,-` for a navigable with no container " +
         "frame element. NOT retained: window_proxy_set_remote_frame_owner proxy_strdup's it" };

  var TOP_LEVEL_URL = { name: "topLevelUrl", type: "string", retained: false,
    why: "§8.1.3.1's top-level creation URL, which §8.1.3.5 reads to decide whether this realm is a SECURE " +
         "CONTEXT and therefore which of Web IDL §3.3.13's members exist in it. The engine refuses an empty " +
         "one, so a document reaching here without it is one whose API surface is silently smaller. NOT " +
         "retained: the agent brings it up through a STACK record nothing can outlive, and its two sinks each " +
         "take their own copy within the call — realm_install_intrinsics builds a JS string out of it " +
         "(core/realm.c) and the WindowProxy proxy_strdup's it, while the secure-context predicate beside them " +
         "only reads it" };

  /* NO `version:` LINE, HERE OR BELOW, AND ITS DELETION IS A MECHANISM RATHER THAN A TIDY-UP. Both interfaces
     carried `version: 0`; mojo.js posted it on every bind and the peer asserted it — and it caught nothing,
     because nothing increments it and no change to a method list moves it. A mojom.js that gained a method,
     renumbered an ordinal or changed a parameter type shipped `0` on both sides, so the check compared 0
     against 0 and passed for exactly the skew it named itself as guarding against. Mojo's `version` is for
     interfaces that EVOLVE across independently-shipped components ([MinVersion], a peer that may legitimately
     be older); there is no such peer here — the renderer's mojom.js is the bytes the offscreen read off this
     same extension — so what has to be asserted is not a number somebody remembers to bump but that the two
     reads were one generation. mojo.js's `wireContract()` derives that from these declarations. */
  g.mojo.defineInterface({
    name: "content.mojom.Renderer",
    methods: [
      { ordinal: 0, name: "Init",
        params: [DOCUMENT, DOCUMENT_URL, DOCUMENT_ID, DOCUMENT_HEADERS, TOP_LEVEL_URL,
                 INHERITED_CSP, INHERITED_CSP_REPORT_ONLY, INHERITED_CSP_SELF_ORIGIN, INHERITED_COEP,
                 INHERITED_COEP_ENDPOINT,
                 INHERITED_COEP_REPORT_ONLY, INHERITED_COEP_REPORT_ONLY_ENDPOINT, INHERITED_REFERRER_POLICY,
                 PARENT_NAVIGABLE, OPENER_NAVIGABLE,
                 CONTAINER_POLICY, ANCESTOR_ORIGINS, FRAME_OWNER, CREATION_SANDBOX_FLAGS],
        reply: [
          { name: "rc", type: "int32",
            why: "qjs_init's own return. Its C body is a wall of CHECKs whose failures abort the instance, so " +
                 "the only value it can produce is 0 — which is exactly why reading it costs nothing and why a " +
                 "non-zero is an entry that started reporting a failure this zone was not listening for" },
          WORKING_SET] },

      /* `Init` returns with the root document's §7.5 load begun; each `Load` fills it for one work quantum and
         hands the renderer back, so a large document is many messages and this zone's event loop runs between
         two of them. The zone sends `Load` until it answers 0 and nothing else to the instance in between. */
      { ordinal: 32, name: "Load",
        params: [],
        reply: [
          { name: "more", type: "int32",
            why: "qjs_load's own return: 1 while the load has bytes left after this quantum, 0 once the document " +
                 "is installed (its realm, navigable and script inventory, which GetBundleId reads). Nothing " +
                 "else; a third value is an engine output this zone refuses" },
          WORKING_SET] },

      { ordinal: 1, name: "Join",
        params: [DOCUMENT, DOCUMENT_URL, DOCUMENT_ID, DOCUMENT_HEADERS, TOP_LEVEL_URL,
                 INHERITED_CSP, INHERITED_CSP_REPORT_ONLY, INHERITED_CSP_SELF_ORIGIN, INHERITED_COEP,
                 INHERITED_COEP_ENDPOINT,
                 INHERITED_COEP_REPORT_ONLY, INHERITED_COEP_REPORT_ONLY_ENDPOINT, INHERITED_REFERRER_POLICY,
                 PARENT_NAVIGABLE, OPENER_NAVIGABLE,
                 CONTAINER_POLICY, ANCESTOR_ORIGINS, FRAME_OWNER, CREATION_SANDBOX_FLAGS, ARRIVAL],
        reply: [
          { name: "rc", type: "int32",
            why: "qjs_join's own return, on Init's rule — the entry CHECKs every precondition and aborts, so a " +
                 "non-zero return is a contract that changed" },
          WORKING_SET] },

      { ordinal: 2, name: "GetBundleId",
        params: [],
        reply: [
          { name: "bundleId", type: "int32",
            why: "qjs_bundle_id returns a C `unsigned` and the wasm hands it back as an i32, so what crosses is " +
                 "SIGNED and the reader takes `>>> 0` — declaring an int32 says that rather than hiding it " +
                 "behind a type the wire does not have. It is never 0: document_bundle_id folds an empty scan " +
                 "to 1 precisely so a 0 cannot key every unidentifiable document to one frontier entry" },
          WORKING_SET] },

      { ordinal: 3, name: "Begin",
        params: [
          { name: "recipes", type: "string", retained: false,
            why: "the parked residue this frontier key last wrote to IndexedDB, replayed as decision vectors. " +
                 "The empty string is a FRESH frontier, which is a different thing from a resumed one that " +
                 "happened to hold nothing" },
          { name: "writer", type: "string", retained: false,
            why: "this zone's record of the module that parked `recipes` (the entry's `program`, a SHA-256 in " +
                 "lower-case hex), or \"\" when it recorded none or hands no residue. The engine decides a " +
                 "same-build resume from this and SetBinaryDigest, and only checks the residue's own claim " +
                 "against it" }],
        reply: [WORKING_SET] },

      /* The module this instance runs (main.c's qjs_set_binary_digest), stated after `Init` and before `Begin`
         by the zone that instantiated it. */
      { ordinal: 37, name: "SetBinaryDigest",
        params: [
          { name: "digest", type: "string", retained: false,
            why: "SHA-256 of the WASM bytes this zone handed the renderer (renderer-host.js programOnce), " +
                 "lower-case hex; the engine CHECKs its shape" }],
        reply: [WORKING_SET] },

      { ordinal: 4, name: "Step",
        params: [],
        reply: [
          { name: "code", type: "int32",
            why: "ENGINE_STEP_DONE (0), ENGINE_STEP_YIELD (2) or ENGINE_STEP_STALLED (3), and nothing else. " +
                 "The three are three different things to do next and the engine is the only zone that knows " +
                 "which: a yield asks to be OUTRANKED, a stall asks to be PAID, DONE ends the session. This " +
                 "declared two while the scheduler produced three, because the ABI folded the stall into the " +
                 "yield — a fold no host can undo, which cost the two-instance driver 10.8 million no-op " +
                 "steps against a peer that had already said what it was owed. The mirror defect is on the " +
                 "same field: a host that branched on a value the engine never produces (1, NEED_FETCH) left " +
                 "the whole qjs_pending->safeFetch->qjs_provide reply path unreachable in the shipped " +
                 "extension. Enumerate the codes; never default one" },
          WORKING_SET] },

      { ordinal: 5, name: "GetResult",
        params: [],
        reply: [
          { name: "result", type: "string",
            why: "the ONE result document, JSON, as result_json composes it — the host does exactly one " +
                 "JSON.parse of it and no consumer re-derives a field. It is never empty: result_json answers " +
                 "nothing only when the composition itself could not be allocated, which is this page's entire " +
                 "finding set being dropped" },
          WORKING_SET] },

      { ordinal: 6, name: "Teardown",
        params: [],
        reply: [WORKING_SET] },

      { ordinal: 7, name: "GetPending",
        params: [],
        reply: [
          { name: "requests", type: "string",
            why: "the REQUESTS flows are parked on — one " +
                 "`METHOD<TAB>DESTINATION<TAB>INITIATOR<TAB>PROVENANCE<TAB>PINNED<TAB>DRIVEN<TAB>CREDENTIALS<TAB>MODE<TAB>" +
                 "REFERRER_POLICY<TAB>REFERRER<TAB>HEADERS<TAB>BODY<TAB>OCCURRENCE<TAB>ADDRESS<TAB>ASKERS<TAB>URL` line " +
                 "each (HEADERS and BODY the digest words of the request's header list and body, OCCURRENCE its " +
                 "occurrence word, ASKERS the comma-joined " +
                 "names of the documents whose parks it folds, which this zone judges it by), " +
                 "newline-joined, \"\" for none, deduped by the PAIR. The field was `urls` and the list was addresses alone, which is a " +
                 "request named by half of itself: a page that issues a GET and a POST to one address parks " +
                 "two, and both settled with whichever body the zone fetched first. TAB can occur in none of " +
                 "them — URL Standard §4.4 URL parsing has the basic URL parser remove every ASCII tab or " +
                 "newline from its input before anything else, Fetch §2.2.1 Methods makes a method a byte " +
                 "sequence matching the method token production, whose tchar (RFC 9110 §5.6.2 Tokens) is " +
                 "VCHAR-only and excludes HTAB, and the three middle fields are fixed tokens. The " +
                 "DESTINATION is Fetch §2.2.5 \"Requests\"' destination, verbatim, and it is what this zone " +
                 "decides the CORB class from: §2.2.5's own SCRIPT-LIKE predicate over it says whether the " +
                 "reply may be ingested as CODE. It replaced a SECOND METHOD on this interface (`GetChunks`, " +
                 "ordinal 8) which answered that from the module loader's register of specifiers and so knew " +
                 "only about dynamic `import()` — a document's own `<script src>` was fetched with no class " +
                 "at all. Its EMPTY value is a real answer (§2.2.5's default, what `fetch()` has) and means " +
                 "DATA. The INITIATOR is HTML §4.12.1 \"The script element\"'s parser-inserted " +
                 "flag, which says whether the BYTES THIS ZONE FETCHED named the request or whether running " +
                 "code did. It is the grammar GetHostRequests already answers in, and an " +
                 "empty list is the empty string and never a NULL pointer turned into the four characters " +
                 "\"null\" and then into one bogus record. The CREDENTIALS MODE is Fetch §2.2.5 " +
                 "\"Requests\"' own — `omit`, `same-origin` or `include`, spelled by " +
                 "core/fetch/fetch.h's `fetch_credentials_token` and by nothing else — and it says WHOSE " +
                 "SESSION PAYS. Only the algorithm that CREATED the request knows it and those algorithms " +
                 "disagree (HTML §2.5.1's create a potential-CORS request and §2.5.4's CORS settings " +
                 "attribute credentials mode give the No CORS state opposite answers), so there is no value " +
                 "a consumer could supply. It crosses as the three-valued token and never as a boolean " +
                 "because `same-origin` is CONDITIONAL on a same-origin test that is the trusted zone's to " +
                 "make: the engine STATES and `safe-fetch.js` DECIDES, composing it with that zone's own " +
                 "willingness to spend the session" },
          WORKING_SET] },

      { ordinal: 38, name: "GetPendingAwaits",
        params: [],
        reply: [
          { name: "requests", type: "string",
            why: "the requests a resumed frontier awaits from a send this zone took before the park, in " +
                 "GetPending's line grammar and never on GetPending: each is answered by `Provide` from that " +
                 "send's record or refused by `Decline`, and is never sent (solver/engine.h's " +
                 "engine_pending_awaits). \"\" for none" },
          WORKING_SET] },

      /* ORDINAL 8 WAS `GetChunks` AND IS NOT REUSED. It answered the module loader's register of specifiers,
         which the CORB class was read out of — a CLASSIFICATION of the GetPending list, filled by one producer
         and therefore silent about every other park: a document's own `<script src>` was fetched with no class
         at all and a cross-origin HTML/JSON body served for it was ingested as data and compiled. Fetch §2.2.5
         "Requests"' DESTINATION is that fact, it is a property of the REQUEST, and GetPending now carries it.
         An ordinal is a method's IDENTITY on the wire (mojo.js asserts uniqueness and never contiguity), so a
         deleted one leaves a hole rather than renumbering the methods after it. */
      { ordinal: 36, name: "GetRequest",
        params: [
          { name: "method", type: "string", retained: false,
            why: "the identity of one GetPending line, field by field as `Provide` takes it" },
          { name: "mode", type: "string", retained: false, why: "the line's request mode" },
          { name: "referrerPolicy", type: "string", retained: false, why: "the line's referrer policy" },
          { name: "referrer", type: "string", retained: false, why: "the line's referrer" },
          { name: "headers", type: "string", retained: false, why: "the line's header list digest word" },
          { name: "requestBody", type: "string", retained: false, why: "the line's body digest word" },
          { name: "occurrence", type: "string", retained: false, why: "the line's occurrence word" },
          { name: "url", type: "string", retained: false, why: "the line's address" }],
        reply: [
          { name: "request", type: "string",
            why: "the header list and body the page composed for that request (Fetch §2.2.5 \"Requests\"), as " +
                 "the JSON text `{headers: [[name, value], …], body: <base64>|null, bodyClass}`, or `null` for " +
                 "an identity no flow is parked on. This zone sends what the page composed, and judges " +
                 "`bodyClass` as the request's `body` signal" },
          WORKING_SET] },

      { ordinal: 9, name: "Provide",
        params: [
          { name: "method", type: "string", retained: false,
            why: "the METHOD half of the request this answers, which GetPending named first on the line. The " +
                 "engine's pending register is keyed on the PAIR, so a reply carrying the address alone lands " +
                 "in `method` at the C entry with every later operand shifted — which is why qjs_provide " +
                 "DCHECKs the method's presence and engine_provide asserts the token production rather than " +
                 "matching nothing in silence. It is the request's " +
                 "identity and not a hint: the answer to a GET is not the answer to a POST of one address" },
          { name: "mode", type: "string", retained: false,
            why: "Fetch §2.2.5 \"Requests\"' request mode, which GetPending named beside the method: the " +
                 "engine keys its pending register on (method, mode, referrer policy, referrer, url), because a " +
                 "`no-cors` and a `cors` request to one address are two requests the trusted zone answers " +
                 "differently" },
          { name: "referrerPolicy", type: "string", retained: false,
            why: "the request's referrer policy as GetPending named it, part of the same key" },
          { name: "referrer", type: "string", retained: false,
            why: "the request's referrer as GetPending named it (\"no-referrer\" or a URL), part of the same " +
                 "key: two referrers are two `Referer` headers and so two requests" },
          { name: "headers", type: "string", retained: false,
            why: "the digest word of the request's header list as GetPending named it, part of the same key" },
          { name: "requestBody", type: "string", retained: false,
            why: "the digest word of the request's body as GetPending named it, part of the same key: two " +
                 "bodies to one address are two requests" },
          { name: "occurrence", type: "string", retained: false,
            why: "the request's occurrence word as GetPending named it, part of the same key: two outstanding " +
                 "fetches of one path are two requests (solver/pending_index.h's PendRequestKey)" },
          { name: "url", type: "string", retained: false,
            why: "the TARGET half of the same request, matched with the method against what a flow parked on " +
                 "— the engine's own qjs_provide DFAILs on a pair nothing is parked on, which is what an " +
                 "invented record produces" },
          { name: "how", type: "string", retained: false,
            why: "how this zone produced the answer: `sent`, `answered-locally` or `unknown`. The engine records " +
                 "the answer under it and refuses any other word" },
          { name: "reach", type: "string", retained: false,
            why: "the asking documents' reach, off this zone's record of them: a provenance word. The engine " +
                 "records the answer under it" },
          { name: "reply", type: "string", retained: false,
            why: "the reply's METADATA as JSON, so it carries its type: a bare string could not say `null` for " +
                 "Fetch §2.2.6 \"Responses\"' network error without it being the four characters \"null\", and could not " +
                 "carry the URL list, the status or the headers at all" },
          { name: "body", type: "array<uint8>?", retained: false,
            why: "Fetch §2.2.5's body is a BYTE SEQUENCE, and the decode this zone used to run (§5.2's text()) " +
                 "destroyed exactly the evidence HTML §8.1.4.2's classic-script decode exists to read. `null` " +
                 "is the network error — no body at all — which a zero-length body is not" }],
        reply: [WORKING_SET] },

      { ordinal: 35, name: "ProvideBody",
        params: [
          { name: "token", type: "string", retained: false,
            why: "the `stream` token the head's `Provide` reply carried, naming the body this record continues " +
                 "(solver/reply_body.h); the engine DFAILs on a token naming no open body" },
          { name: "state", type: "string", retained: false,
            why: "`more`, or how the body ended: `end`, `network` (Fetch §4.7 HTTP-network fetch's abnormal end, " +
                 "which errors the stream with a TypeError) or `decline` (the zone stopped waiting)" },
          { name: "body", type: "array<uint8>", retained: false,
            why: "this read's bytes, a byte sequence the engine enqueues as one chunk; an empty one is a record " +
                 "that only ends the body" },
          { name: "meta", type: "string", retained: false,
            why: "the end's computed type (read beside the whole body, as `Provide`'s reply states it), a " +
                 "failure's reason, or the empty string for `more`" }],
        reply: [WORKING_SET] },

      /* Ordinals 10 (`GetTopWeight`) and 11 (`SetYieldFloor`) are not reused: Level 1 no longer reads a flow
         weight across documents, and its account is `GetLevel1Account` (30). */
      { ordinal: 30, name: "GetLevel1Account",
        params: [],
        reply: [
          { name: "account", type: "string",
            why: "`{\"runnable\":0|1,\"paid\":…,\"pulls\":…}` as qjs_level1_account composes it: " +
                 "whether a member can take the thread now, the novel value this instance has landed (one " +
                 "point per novel identity), and the quanta of work it was served. The trusted zone ranks " +
                 "documents by a bound on value per pull over these, " +
                 "and ranks a non-runnable instance last" },
          WORKING_SET] },

      { ordinal: 12, name: "RequestPark",
        params: [],
        reply: [WORKING_SET] },

      { ordinal: 13, name: "EmitPartial",
        params: [
          { name: "whole", type: "int32", retained: false,
            why: "1 for every row of the document, 0 for its surface, which states `_wfq`, `_cold` and `_heap` as " +
                 "null (solver/result.h's ResultRows): those three walk every member and the heap, on the " +
                 "renderer's thread and charged to no flow, so the merge cadence asks for the surface and a " +
                 "census reader asks for the whole" }],
        reply: [WORKING_SET] },

      { ordinal: 14, name: "GetHostRequests",
        params: [],
        reply: [
          { name: "requests", type: "string",
            why: "`id<TAB>asker<TAB>op` per line, `asker` naming the asking document — the flows suspended on " +
                 "something only the host can do. It deliberately " +
                 "does NOT dedupe (two identical questions from two flows are two questions), so a record " +
                 "dropped here is a flow parked forever on an answer nobody will send" },
          WORKING_SET] },

      { ordinal: 15, name: "HostAnswer",
        params: [
          { name: "request", type: "int32", retained: false,
            why: "the id engine_host_answer walks every flow's register for. The engine's counter starts at 1, " +
                 "so a 0 answers a call site that does not exist and the answer is dropped on the far side" },
          { name: "answer", type: "string", retained: false,
            why: "the answer as JSON, carrying its type across the seam exactly as a reply's metadata does" },
          { name: "completion", type: "int32", retained: false,
            why: "ECMA-262 6.2.4's completion TYPE — 0 NORMAL, 1 THROW. An answer is a completion record and " +
                 "not a value: this zone fetched bytes rather than running another instance's program, so it " +
                 "has nothing to have thrown in, while a relayed cross-agent operation answers with 1 and the " +
                 "thrown value, which is what lets the asking page's try/catch run" },
          { name: "body", type: "array<uint8>?", retained: false,
            why: "the fetched bytes beside the record, for Provide's reason — a Document is parsed from a byte " +
                 "sequence and XHR §3.6.6 decodes the RECEIVED bytes with the final encoding. `null` is the " +
                 "positive statement that this answer has none, which is what every request kind whose answer " +
                 "is a number or a document NAME is" }],
        reply: [WORKING_SET] },

      /* The answer to a rendezvous that is a network send (an `xhr.send` op), which the engine records as a reply
         under the request's identity, as it records a Provide: HostAnswer refuses such an answer. */
      { ordinal: 41, name: "HostReply",
        params: [
          { name: "request", type: "int32", retained: false,
            why: "the id engine_host_reply walks every flow's register for, on HostAnswer's rule" },
          { name: "how", type: "string", retained: false,
            why: "how this zone produced the answer: `sent`, `answered-locally` or `unknown`, Provide's words" },
          { name: "reach", type: "string", retained: false,
            why: "the asking document's reach, off this zone's record of it: a provenance word, as Provide's" },
          { name: "answer", type: "string", retained: false,
            why: "the reply record as JSON (Fetch §2.2.6 \"Responses\"' status, status message, header list, URL " +
                 "list, type and computed type), a record with no body for the network error" },
          { name: "body", type: "array<uint8>?", retained: false,
            why: "the reply's bytes beside the record; `null` is the network error's absent body" }],
        reply: [WORKING_SET] },

      { ordinal: 16, name: "GetHostNotices",
        params: [],
        reply: [
          { name: "notices", type: "string",
            why: "the engine's one-way notices, newline-joined — a navigable created, a message posted, a " +
                 "cross-agent operation answered or HANDED BACK, a world of this instance ended, a PEER's " +
                 "world segment carried into this park's residue. This zone OWES each of them an action: a notice read and " +
                 "discarded is a document nothing runs and a message nothing delivers. The last two are a " +
                 "PAIR and the second is why the first has a deadline: `world.gone` is broadcast to the LIVE " +
                 "pool, and `world.parked` names the worlds a COLD document is still holding a segment for, " +
                 "so a death announced between them has nowhere to be delivered unless this zone holds it" },
          WORKING_SET] },

      { ordinal: 17, name: "Route",
        params: [
          { name: "record", type: "string", retained: false,
            why: "the delivery record verbatim, in the engine's own grammar — this zone routes TEXT, because " +
                 "only an engine knows what a name in another agent's namespace means" },
          { name: "senderOrigin", type: "string", retained: false,
            why: "the SENDER'S ORIGIN, stamped by the TRUSTED zone and never by the untrusted engine. " +
                 "SECURITY.md: a forgeable event.origin defeats every origin check in every bundle the engine " +
                 "analyses — it would report exploits that are not real and miss ones that are — so the engine " +
                 "never supplies one, and this parameter is where the trusted statement crosses" },
          { name: "due", type: "string", retained: false,
            why: "the record's due point on the receiving instance's reply clocks, a decimal the zone computes " +
                 "from the posting flow's clock and the two instances' origins (lib/reply-schedule.js); each " +
                 "receiving timeline delivers it once its own clock reaches that point, as a network answer lands" }],
        reply: [WORKING_SET] },

      { ordinal: 18, name: "Perform",
        params: [
          { name: "token", type: "string", retained: false,
            why: "the rendezvous token this zone minted for the asking flow. The peer answers BY RUNNING A " +
                 "PROGRAM on its own frontier, so the completion does not exist when this call returns and " +
                 "arrives later as a notice echoing this token verbatim" },
          { name: "record", type: "string", retained: false,
            why: "the cross-agent operation, in remote_object.c's grammar — a member whose value is an OBJECT " +
                 "crosses as a NAME in the answering agent's namespace, which JSON could only either " +
                 "serialize (returning something that is not the thing) or drop" }],
        reply: [WORKING_SET] },

      { ordinal: 19, name: "HostAnswerRemote",
        params: [
          { name: "request", type: "int32", retained: false,
            why: "the host-request id of the flow that asked, on HostAnswer's rule" },
          { name: "world", type: "string", retained: false,
            why: "which of the answering document's TIMELINES computed this completion, in world_serialize's " +
                 "grammar and relayed verbatim off the notice that carried it. A peer's document state IS its " +
                 "flows, so one question has N true answers — and this field is the only thing that tells a " +
                 "SECOND timeline (a fork the asking flow owes) from ONE timeline's answer delivered TWICE (a " +
                 "relay defect). Without it both look identical and the receiving engine cannot assert on " +
                 "either" },
          { name: "marks", type: "string", retained: false,
            why: "the answering timeline's path marks (engine_arrival_token's word), relayed verbatim. The arm " +
                 "that takes this answer rests on that timeline's forced, driven or pinned path, so its own " +
                 "requests carry the marks the answer was computed under" },
          { name: "completion", type: "string", retained: false,
            why: "the peer's completion record, RELAYED WHOLE and unread for Perform's reason. An empty one is " +
                 "not `undefined`, it is a relay that lost the peer's answer, and the engine's own decoder " +
                 "says so at the other end" }],
        reply: [
          { name: "taken", type: "int32",
            why: "1 if a flow took the completion, as its first answer, a standby's, or another timeline to fork " +
                 "an arm over; 0 if none did. A zero has three readings, as `HostAnswer`'s miss has one: the " +
                 "asking flow is gone, its session closed, or every flow holding the request refused the " +
                 "answering timeline by its commitment record (a standby forecloses the timelines its family took)" },
          WORKING_SET] },

      { ordinal: 28, name: "HostAnswersExhausted",
        params: [
          { name: "request", type: "int32", retained: false,
            why: "the host-request id of the flow that asked, recovered from the token of a " +
                 "`remoteop.exhausted` notice: no timeline of the answering document will answer it again, so " +
                 "the standby the asking family keeps for later timelines' answers retires" }],
        reply: [WORKING_SET] },

      { ordinal: 29, name: "NoveltyLearn",
        params: [
          { name: "text", type: "string", retained: false,
            why: "the identities this instance's cluster has already emitted, in solver/novelty.h's set text " +
                 "(the spelling line, then `<kind> <32 hex>` per line, a drive line with its count), unioned from the " +
                 "`_novelty.identities` of every result of that cluster in every session. The engine pays a " +
                 "credit only for an identity absent from it, so a set handed late pays a second document for " +
                 "what the first found; the entry parses and copies every line inside the call" }],
        reply: [WORKING_SET] },

      { ordinal: 20, name: "WorldGone",
        params: [
          { name: "world", type: "string", retained: false,
            why: "the name of a world ANOTHER instance has finished with — its flow left that instance's " +
                 "frontier, or its whole session parked into a generation that will never mint again. This " +
                 "instance holds a COW segment for every foreign world that ever reached it (solver/world.h), " +
                 "materialized on arrival and released only when told, so without this record an instance that " +
                 "answered anything holds a foreign flow's state for the rest of its process and can never " +
                 "park. It carries no target document and no sender origin, and both absences are the design: " +
                 "the sending engine does not track which peers a flow reached — releasing a world with no " +
                 "segment is a no-op, so tracking it would be state kept only to avoid one — which is why this " +
                 "zone BROADCASTS it, and nothing on the receiving side runs page code, so there is no " +
                 "`event.origin` for a stamp to be the truth of" }],
        reply: [WORKING_SET] },

      /* THE OTHER HALF OF `Join`, AND THE TWO ARE ONE NAVIGATION. `Join` adds the Document the browser
         navigated TO; this names the one it navigated AWAY FROM, so the instance stops running two tops for
         one traversable. It takes `DOCUMENT_ID` and nothing else because everything else about the outgoing
         document is already inside the agent — it was rooted or joined there, with its address, its origin,
         its response and its policy container — and the one fact only this zone holds is WHICH of the several
         documents an origin-keyed agent cluster contains the browser replaced.
         IT IS HTML §7.4.6.1 "Updating the traversable"'s DEACTIVATE A DOCUMENT FOR A CROSS-DOCUMENT NAVIGATION
         and NOT §7.3.1.6 "Navigable destruction": a navigation destroys no navigable, it replaces the Document
         active in one. Both reach §7.5.10 "Destroying documents" one step down, which is why the engine serves
         them from one machine.
         NO `rc`. Every precondition qjs_unload has is a CHECK or a DCHECK that aborts the instance — the
         document is one this agent holds, or it is not — so there is no value for a reply field to carry, and
         the acknowledgement is the working set alone (a void entry still answers, so a WASM abort inside it
         reaches this zone as a rejection rather than as silence). */
      /* THE INCOMING DOCUMENT'S NAME DOES NOT TRAVEL, AND THAT IS HTML §7.5.9 "Unloading documents" READ
         RATHER THAN A FIELD DROPPED. Step 6 of unload-a-document-and-its-descendants queues the operation's
         global task on the OUTGOING document's own relevant global object, so the queue home is a fact about
         `DOCUMENT_ID` and about nothing else; §7.5.9's optional `newDocument` feeds only the document unload
         timing info, which the engine does not carry, and its step 3 is the standard's own answer for an
         absent one. This method used to carry `incomingDocId` so the engine could queue in THAT document's
         realm, which is the one thing a cross-origin navigation cannot supply — an instance is an
         origin-keyed agent cluster, so that Document loads into a PEER and no such realm exists on the side
         being asked to unload. What the engine no longer reads may not keep crossing: a wire field with no
         consumer is a fact leaving a trust boundary for nobody. The ORDER of the two halves is still checked,
         in the zone that performs them and over the table only that zone holds (bridge.js's engineUnload). */
      { ordinal: 21, name: "Unload",
        params: [DOCUMENT_ID],
        reply: [WORKING_SET] },

      /* THE CROSS-INSTANCE SEAM'S LIFETIME HALF, and it belongs with `Route`/`Perform`/`HostAnswerRemote`
         rather than at the end of a list — the ordinal is 22 because an ordinal is an IDENTITY that is
         appended and never reused, and nothing about where a method is DECLARED follows from it.
         WHAT IT IS FOR. `Route`, `Perform` and `WorldGone` all carry a record INTO a document that is still
         there to receive one; this is what makes that true. A document another agent holds a WindowProxy for
         may not run its timelines out (solver/engine.h's `engine_set_referenced`): its last flow reports
         itself host-owed instead of finishing, so a `windowproxy.get`, a delivery or a `w.length` still has a
         timeline to be answered in. Without it a peer this zone provisions runs its scripts, drains, closes
         its session — and the creator's first cross-origin read arrives at a document with nothing left to
         run the getter in, which the engine reports from the FAR side (engine_route's drained-instance
         assert) one boundary away from the zone that made the decision.
         IT IS DECLARED BY THE PROVISIONING ZONE BECAUSE IT IS A FACT ABOUT PROVISIONING. An instance exists
         because some other agent created its navigable, which the engine cannot see for itself and which the
         routing table SECURITY.md gives this zone has by construction. */
      { ordinal: 22, name: "SetReferenced",
        params: [
          { name: "referenced", type: "int32", retained: false,
            why: "1 if some other instance holds a WindowProxy for this instance's document and 0 if none " +
                 "does — the two answers a provisioning zone can give, and `qjs_set_referenced` refuses a " +
                 "third because a value that is neither would be read by whichever arm the scheduler's test " +
                 "happens to be written as. It crosses BEFORE `Begin`: the flag decides whether the LAST " +
                 "timeline may finish, so a session that has already been seeded may already have taken that " +
                 "decision, and the C entry asserts `!g_begun` rather than accepting a statement about a " +
                 "frontier that has drained. It is NOT a session fact — it survives `Teardown`, because " +
                 "whether a peer holds a proxy is a property of the instance's PROVISIONING and not of any " +
                 "one run of its frontier" }],
        reply: [WORKING_SET] },

      /* THE OTHER WAY TO ANSWER A REQUEST ON `GetPending`, AND IT IS A SECOND METHOD RATHER THAN A FLAG ON
         `Provide` BECAUSE IT IS A DIFFERENT ACT. `Provide` hands the engine a RESPONSE — a reply record, or
         the JSON `null` that is Fetch §5.6 "Fetch methods"' network error — and settles the park either way.
         That is the honest answer wherever a real browser performing this same request would also produce a
         network error (a blocked scheme, a §4.10 "CORS check" failure, a CORB-blocked body). Where none would
         — the firing policy declining to spend an act at an unwidened origin, the destructive deny list, a
         method this zone cannot issue — there is no response and there is nothing about the origin to relay,
         and sending `null` for one of those tells the flow the server was unreachable for a request nobody
         sent. A boolean on `Provide` would put those two in one record with a field deciding which, which is
         exactly the fold ordinal 4's own `why` describes as a fold no host can undo. */
      /* The root document's arrival, stated beside SetReferenced and for its reason: a provisioning fact the
         engine cannot see, crossing after `Init` and before `Begin` (qjs_set_arrival asserts both). */
      { ordinal: 26, name: "SetArrival",
        params: [ARRIVAL],
        reply: [WORKING_SET] },

      /* The attacker's site the person configured (main.c's qjs_set_attacker_site), stated in the same window
         as the arrival and for the same reason: every origin a message search composes is under it. */
      { ordinal: 33, name: "SetAttackerSite",
        params: [
          { name: "site", type: "string", retained: false,
            why: "a host of at least two lowercase letter-digit-hyphen labels, which the zone parsed out of the " +
                 "person's configuration (lib/attacker-site.js) and the engine CHECKs again" }],
        reply: [WORKING_SET] },

      /* A verify session's re-fire (main.c's qjs_refire), stated in the same window as the attacker's site: the
         finding's recipe becomes this instance's one frontier member under the session's marker. Ordinal 39 was
         `SetWitnessMarker` and is not reused: the engine mints its own analysis marker (solve.c's solve_init). */
      { ordinal: 40, name: "Refire",
        params: [
          { name: "recipe", type: "string", retained: false,
            why: "lower-case hex of a finding's recipe octets (solver/recipe.h), as the instance that fired it " +
                 "stated them and this zone carried them; the engine reads them as input and refuses a malformed one" },
          { name: "marker", type: "string", retained: false,
            why: "fifteen decimal digits, the first not zero, which this zone minted for one verify session and " +
                 "never reuses; the engine CHECKs the class" }],
        reply: [
          { name: "refusal", type: "string",
            why: "\"\" when the recipe is queued, else solve_recipe_member's reason for refusing it" },
          WORKING_SET] },

      /* The environment a resumed residue ran under (main.c's qjs_adopt_environment), crossing after `Init` and
         before `ReceiveCookies`: a cookie's expiry is the instance's first clock read. */
      /* The park document (main.c's qjs_park_next), read from the instance's disk tier page by page before Teardown. */
      { ordinal: 43, name: "GetPark",
        params: [],
        reply: [
          { name: "park", type: "string",
            why: "the ';'-joined records qjs_begin takes, \"\" for a session that parked nothing" },
          WORKING_SET] },

      { ordinal: 42, name: "AdoptEnvironment",
        params: [
          { name: "lines", type: "string", retained: false,
            why: "one `api call value` line per entry of the `environment` the parked instance's result stated, " +
                 "which this zone stored beside its residue; the engine reads them as input and refuses one its " +
                 "record cannot adopt" }],
        reply: [
          { name: "refusal", type: "string",
            why: "\"\" when every line is adopted, else the environment record's reason for refusing one" },
          WORKING_SET] },

      /* Set-Cookie fields for this instance's jar (main.c's qjs_receive_cookies): every pair of a response the
         zone fetched whose URL has this cluster's origin, crossing after `Init` and before `Begin` for the
         root, and before `Join` for a joined document. */
      { ordinal: 31, name: "ReceiveCookies",
        params: [
          { name: "setCookies", type: "string", retained: false,
            why: "a JSON array of [URL, Set-Cookie field] pairs, each URL of this instance's origin — the zone " +
                 "routes every pair to its own origin's cluster, and the engine asserts that it did" }],
        reply: [WORKING_SET] },

      { ordinal: 23, name: "Decline",
        params: [
          { name: "line", type: "string", retained: false,
            why: "the GetPending line this zone judged, verbatim: its identity fields are the ones `Provide` is " +
                 "keyed on, because a refusal answers the same question a reply answers, and its folded fields " +
                 "(the provenance, witness and drive vector, destination, credentials mode and askers) say " +
                 "which parks the judgment covers. A park that joined while the answer was owed and that the " +
                 "line does not absorb stays parked and is listed on a line of its own; `engine_decline` " +
                 "DFAILs on a request no flow is parked on, for the reason `Provide` does" },
          { name: "reason", type: "string", retained: false,
            why: "why this zone will not make the request, in the zone's own words. It is not diagnostics: " +
                 "the flow refused here will not drain this session, so this sentence is the only account " +
                 "anybody ever gets of it, and it is what says what would change the answer — " +
                 "`blocked-signal:<name>=<value>` names the ROW of the person's own per-origin egress " +
                 "control that holds it, and ticking that value is what would make the request fire; " +
                 "`blocked-destructive` names a refusal nothing reopens. The party that refused is the only " +
                 "party that knows which rule fired, which is why the grade and the sentence both travel " +
                 "from the chokepoint rather than being re-derived by a reader" }],
        reply: [WORKING_SET] },

      /* THE SAME REFUSAL FOR A SYNCHRONOUS REQUEST, AND IT IS A SEPARATE METHOD BECAUSE IT IS KEYED ON A
         DIFFERENT THING. `Decline` above names a (method, url) pair, because that is what the engine's pending
         register is keyed on. A synchronous request has no address to be keyed by — its whole identity is the
         rendezvous id `GetHostRequests` handed out — and `pending_push` deliberately keeps that kind OUT of the
         pair index, so `Decline` provably cannot reach one: it matched nothing, the refusal was recorded for
         nobody, and the asking machine stayed parked for the session with no account of why.
         IT IS ALSO NOT A `completion` ON `HostAnswer`, by that method's own test: the completion is a parameter
         there because a return and a throw are ECMA-262 6.2.4's two completions of ONE call. A refusal is not a
         completion of the operation; the operation did not happen. Widening that enum would deliver a refusal to
         the asking machine as a value it consumes. */
      { ordinal: 24, name: "HostDecline",
        params: [
          { name: "request", type: "int32", retained: false,
            why: "the rendezvous id — the same one `GetHostRequests` put before the TAB and the same one " +
                 "`HostAnswer` carries, because a refusal answers the question a reply answers. Exactly one " +
                 "flow's register can name an unanswered id (a fork unshares that record and mints a fresh " +
                 "one), so this reaches one call site or none" },
          { name: "reason", type: "string", retained: false,
            why: "why this zone will not perform the request, in the zone's own words and in the same " +
                 "vocabulary `Decline` carries — `blocked-signal:<name>=<value>` names the ROW of the " +
                 "person's own per-origin egress control that holds it, which is what says a widening would " +
                 "make it fire. For a §7.4 navigation this is the whole account of a frame that stays at the " +
                 "`about:blank` §7.3.1.3 \"Child navigables\" created it holding" }],
        reply: [
          { name: "matched", type: "int32",
            why: "1 if a flow was parked on that id, 0 if none was. A zero is NOT an error and carries the " +
                 "same reading `HostAnswer`'s does for the same miss: the asking flow can be gone by the time " +
                 "this zone decides, and then nobody is waiting. It is reported rather than swallowed because " +
                 "a zone that refuses requests nothing is parked on is a zone whose own pairing has drifted" },
          WORKING_SET] },

      /* CSP §4.1.2 "Should request be blocked by Content Security Policy?" asked of a document this instance
         holds, for its answer alone (main.c's qjs_check_request_policy): no report, no event, no flow. The
         trusted zone holds no CSP matcher, so the instance holding the document is the one that answers. */
      { ordinal: 25, name: "CheckRequestPolicy",
        params: [
          DOCUMENT_ID,
          { name: "url", type: "string", retained: false,
            why: "the request's URL as the zone's URL parser serialized it, which the engine's parser accepts " +
                 "against no base" },
          { name: "destination", type: "string", retained: false,
            why: "Fetch §2.2.5's destination of the request, the string CSP §6.8.1 \"Get the effective " +
                 "directive for request\" switches on; the empty string for a fetch()" }],
        reply: [
          { name: "verdict", type: "string",
            why: "`allowed`, or `blocked` and a TAB and the CSP §6.8.4 directive that refused the request" },
          WORKING_SET] },

      /* HTML §7.1.7's referrer policy item of a document this instance holds, as its parse left it (main.c's
         qjs_referrer_policy): Referrer Policy §8.1 over the response, then HTML §4.2.5.1's meta `referrer`. The
         zone asks after `Begin` or `Join` and before any step, for a load that speaks as that document. */
      { ordinal: 27, name: "GetReferrerPolicy",
        params: [DOCUMENT_ID],
        reply: [
          { name: "referrerPolicy", type: "string",
            why: "a Referrer Policy §3 policy, or the empty string for a container that states none" },
          WORKING_SET] },
    ],
  });

  /* ── The renderer's disk tier, called by the renderer and implemented by this zone (engine/host/solver/
     spill_js.h, lib/spill-store.js): at its RAM floor an instance moves bytes out of its memory and reads them
     back within its own life. Each pipe is bound to one renderer by the zone's binder, which keys the entries by
     that renderer's principal and routing id, so a key on this wire names only an entry of the asking instance.
     The bytes are a renderer's and are read back only by it; the zone interprets none of them. */
  var SPILL_KEY = { name: "key", type: "double",
    why: "an entry's name, a positive integer this zone minted for the asking instance; a read of a name it did " +
         "not mint for that instance is refused" };
  g.mojo.defineInterface({
    name: "storage.mojom.SpillStore",
    methods: [
      { ordinal: 0, name: "Write",
        params: [{ name: "bytes", type: "array<uint8>", why: "the entry's bytes, the parts the engine wrote, joined" }],
        reply: [{ name: "key", type: "double",
                  why: "the entry's name, a positive integer, or 0 when the configured disk share or the disk " +
                       "refused it, which leaves the bytes in the renderer" }] },
      { ordinal: 1, name: "ReadRange",
        params: [SPILL_KEY,
                 { name: "offset", type: "double", why: "the first byte of the entry to read" },
                 { name: "length", type: "double", why: "how many bytes to read from there" }],
        reply: [{ name: "bytes", type: "array<uint8>?",
                  why: "exactly `length` bytes, or null when the entry or the range is not the instance's" }] },
      { ordinal: 2, name: "Drop",
        params: [SPILL_KEY, { name: "length", type: "double", why: "the entry's whole length, as it was written" }],
        reply: null },
    ],
  });

  /* ── THE BROWSER'S CONTROL INTERFACE TO A CHILD PROCESS. Chromium's `content.mojom.ChildProcess` is the
     interface the browser holds to every child; this is the one method of it we need, and it is here rather
     than folded into another interface because "how much IPC does that process have open" is a fact about the
     PROCESS and not about anything it serves. */
  g.mojo.defineInterface({
    name: "content.mojom.ChildProcess",
    methods: [
      { ordinal: 0, name: "GetMojoStats",
        params: [],
        reply: [
          { name: "remotes", type: "string", why: "interfaces this process calls OUT on, comma-joined and sorted" },
          { name: "receivers", type: "string", why: "interfaces this process IMPLEMENTS, comma-joined and sorted" },
          { name: "endpoints", type: "int32",
            why: "open pipe endpoints in this process — a Remote and a Receiver each hold one END, so this is " +
                 "the process's half of every pipe it is on" }] },
    ],
  });
})(self);
