// lib/popup-handlers.js — Popup command handlers: the dispatch for every popup-triggered action (get state,
// send/replay, export, rename, clear, exploit-probe, message-console, etc.). The brain wires the onMessage
// listener to handlePopupMessage; this file holds the command logic. Extracted from the offscreen-brain.js
// monolith (one problem per file); loaded before it, resolves the per-command backends (lib/send.js,
// lib/encode.js, buildExportRequest, startExploitProbe, serializers) at call-time.

/* `sender` IS NAMED RATHER THAN `_sender` BECAUSE ONE CASE NOW RELIES ON IT. The router gates this whole
   function on SECURITY.md's document→document rule (`sender.origin === EXTENSION_ORIGIN`, browser-set, and
   the opaque `"null"` a sandboxed extension page carries is not it), and EGRESS_POLICY re-asserts that where
   it is relied on — CLAUDE.md is explicit that a privilege justified by a sentence about who the callers are
   is not scoped at all, and that this project has already made that exact mistake once. */
async function handlePopupMessage(msg, sender, sendResponse) {
  await _globalStoreReady;
  const tabId = msg.tabId;            // aggregate/UI filter + Chrome routing (NEVER a storage key)
  const documentId = msg.documentId;  // per-document RPC target (resolved via _docFromMsg)

  switch (msg.type) {
    case "GET_STATE": {
      // A matched document, else a transient empty view so the popup still shows
      // the GLOBAL cumulative moat (serializeTabData overlays globalStore).
      const tab = _docFromMsg(msg) || _emptyDocView();
      const data = serializeTabData(tab);
      sendResponse(data);
      return;
    }

    case "GET_FRAMES": {
      /* THE BROWSER ANSWERS THREE DIFFERENT THINGS AND THIS HANDLER USED TO ANSWER ONE FABRICATED THING.
         chrome/common/extensions/api/web_navigation.json declares getAllFrames' result `"optional": true`,
         "A list of frames in the given tab, null if the specified tab ID is invalid", and every item's
         `documentId` as a NON-optional string (only `parentDocumentId` is optional). So the producer speaks:
           • null            — THE TAB ID IS INVALID (it went away between the popup's tabs.query and this call);
           • []              — the tab resolves and holds NO web document webNavigation reports (a chrome://
                               page, the New Tab page, an extension page — MEASURED: an extension page
                               answers exactly [], not an error);
           • [frame, …]      — the frames, each carrying a real documentId.
         What stood here collapsed all three into a MANUFACTURED frame:
           `catch { console.debug }` → `_wnFrames || []` → `out.length ? out : [{documentId:null,url:"",…}]`,
         plus `f.documentId || null` defaulting a field the IDL marks non-optional. The fabricated frame is
         CLAUDE.md's named defect exactly — a plausible datum indistinguishable from a measurement — and its
         whole observable effect was measured in the rendered popup: with no web document in the tab the
         Request Context stayed visible and read "Credentials: waiting for document…" and the Send button
         "Waiting for the page's document to be ready…", FOREVER, because nothing was coming. The browser had
         already answered definitively; this handler turned that answer into a pending state. It also defeated
         popup.js's own `frames.length > 0` assert, which the fabrication satisfied — the assert asserted that
         the fabricator had run.
         frameType stays the only trustworthy "is this the main frame" signal — a fenced frame reports
         "fenced_frame", so it CANNOT impersonate the outermost frame (a self-reported isTop could). Each
         frame's AUTHORITATIVE origin comes from the DURABLE _docOrigins map by documentId (it survives buffer
         reclamation after review); frameId is Chrome's routing id for tabs.sendMessage, never an identity.
         NO try/catch: the SW is this extension's own service worker and a sendMessage to it STARTS it, so a
         rejection is that relay broken, not a state — it must be loud here, at its origin, rather than become
         a frame list. (Checked before blaming it: the reported "swRpc failed — the MV3 service worker was not
         running" never happened; getAllFrames answered, with the real documentId, on every measurement.) */
      DCHECK(typeof tabId === "number",
             "GET_FRAMES was asked for a frame tree without a numeric tabId — the popup sends the tab its " +
             "own tabs.query answered with, so anything else is that query broken and webNavigation would " +
             "be asked about a tab nobody named");
      const _wnFrames = await swRpc("webNavigation.getAllFrames", { tabId });
      if (_wnFrames === null || _wnFrames === undefined) {
        // The IDL's own words for this: "null if the specified tab ID is invalid". A POSITIVE fact about the
        // TAB — never flattened into a statement about its frames. (`undefined` cannot survive the structured
        // clone in swRpc's {ok,result} envelope, so it arrives as null; both spellings mean the one thing.)
        sendResponse({ tabResolved: false, frames: [] });
        return;
      }
      DCHECK(Array.isArray(_wnFrames),
             "webNavigation.getAllFrames answered with neither an array nor null — its IDL declares exactly " +
             "those two (`optional` array, null for an invalid tab id), so a third shape is the swRpc relay " +
             "corrupting the reply and every document identity below would be built out of it");
      sendResponse({
        tabResolved: true,
        frames: _wnFrames.map((f) => {
          DCHECK(typeof f.documentId === "string" && f.documentId.length > 0,
                 "a frame the browser reported carries no documentId — web_navigation.json declares it a " +
                 "non-optional string, and it is the ONLY stable per-document identity this zone keys on, so " +
                 "without it the popup cannot name the document it is looking at and would show the global " +
                 "moat as if it were this page's");
          DCHECK(typeof f.frameId === "number",
                 "a frame the browser reported carries no numeric frameId — it is Chrome's routing id for " +
                 "tabs.sendMessage, so a send would be routed at nothing");
          DCHECK(typeof f.url === "string",
                 "a frame the browser reported carries no url string — the frame picker labels the frame " +
                 "with it and lib/popup-discovery.js reads it as the pinned document's ADDRESS");
          DCHECK(f.frameType === "outermost_frame" || f.frameType === "fenced_frame" || f.frameType === "sub_frame",
                 "a frame the browser reported carries a frameType outside extensionTypes.FrameType (`" +
                 f.frameType + "`) — isMain is decided by it precisely because a fenced frame must not be " +
                 "able to impersonate the outermost one, and an unknown value would silently answer 'not main'");
          return {
            frameId: f.frameId,
            documentId: f.documentId,
            url: f.url,
            origin: _originForDoc(f.documentId),
            isMain: f.frameType === "outermost_frame",
          };
        }),
      });
      return;
    }

    /* THE THREE ON-DEMAND LEARNING COMMANDS. Each is a USER ACTION over one endpoint or service — the popup
       asks, this zone performs the request as the page, and the answer merges into the store. They were
       deleted on the ground that nothing in the popup posts them, which is true and is a missing BUTTON: a
       backend with no caller is a UI gap, and deleting the backend closes the gap by removing the capability.
       The backends are lib/req2proto.js (`probeEndpoint`, `discoverServiceInfo`) and lib/discovery-probe.js
       (`fetchDiscoveryForService`).
       So "user action" is a VALUE here: all three are operator sends (`safeFetchOperator`), which speak AS
       THE PAGE with the person's cookies and no destructive-path deny list because a human composed what they
       carry — so the grade and the browser-set `sender` are stated HERE, where the human's message arrives, and
       carried down. What proves
       it for each of the three is one line of popup code: lib/popup-discovery.js's `initDiscoveryPanel`
       registers a `click` listener on the panel body and `_discAction` is the only site that posts any of
       these three types, so a message of one of these types exists only because a button was pressed. Nothing
       else in the extension posts them (they are named in popup.html's comment, popup-discovery.js and this
       switch, and nowhere else).
       THE SHARPER QUESTION, NAMED RATHER THAN BURIED: FETCH_DISCOVERY's backend may TAIL into a malformed POST
       error probe when the published document does not describe the seed's method, and the person who pressed
       "fetch discovery" read neither that verb nor that body. The grade is the ACT's and it propagates to what
       the act initiates — the same reading under which pressing the button authorises a dozen well-known-path
       GETs the person also did not read — but the honest statement of the residual is that the BUTTON's label
       is what makes that reading true, and the button says "fetch discovery". That is a UI-honesty question
       about what the surface shows, not a transport question, and it is not answered here. */

    case "PROBE_ENDPOINT": {
      const _pdoc = _docFromMsg(msg);
      if (!_pdoc) { sendResponse(null); return; }
      probeEndpoint(_pdoc.documentId, msg.endpointKey, PAGE_CONTEXT_USER_INITIATED, sender).then((result) => {
        sendResponse(result);
      });
      return true;
    }

    case "DISCOVER_SERVICE": {
      const tab = _docFromMsg(msg);
      if (!tab) { sendResponse(null); return; }
      const ep = tab.endpoints.get(msg.endpointKey);
      if (!ep) {
        sendResponse(null);
        return;
      }

      checkEndpointRecord(ep, "DISCOVER_SERVICE, key " + JSON.stringify(msg.endpointKey));
      const headers = {};
      const discoverUrl = new URL(ep.url);
      discoverUrl.searchParams.delete("key");
      /* THE SERVICE IS ON THE RECORD, and re-deriving it here was the same defect as the five names the
         comment below records: `|| extractInterfaceName(new URL(ep.url))` re-ran lib/grouping.js's classifier
         over the address, which is the very computation lib/merge.js already ran to WRITE `service` — so the
         two could disagree (merge.js refines the name by observed prefix afterwards) and the probe would be
         filed under a service the moat does not use. It answered only for an absent field, and there is none. */
      const svc = ep.service;
      /* THE KEY COMES FROM THE KEY STORE, AND ITS INJECTION POINT IS THE ONE IT WAS OBSERVED IN. `if (ep.apiKey)
         { ep.apiKeySource === "url" ? … : X-Goog-Api-Key }` stood here and NEITHER name exists on an endpoint
         record: lib/merge.js is the extension's only `endpoints.set` and writes exactly the names
         lib/endpoint-record.js declares. Both reads were undefined on every endpoint, so the probe went out
         with no key while looking like it was choosing where to put one.
         collectKeysForService is the real producer (the search lib/send.js uses), and lib/keys.js records WHERE
         each key was seen — "url" or "header:<name>". A key seen only in a response body has no observed
         injection point and none is invented: a guessed `X-Goog-Api-Key` on a third-party host is a Google
         header the server does not recognise, which is a fabricated request, not a probe. */
      const _svcKeys = collectKeysForService(tab, svc, discoverUrl.hostname);
      if (_svcKeys.length) {
        const _k = _svcKeys[0];
        const _kEntry = tab.apiKeys.get(_k);
        DCHECK(!!_kEntry, "a key collectKeysForService returned is not in this document's key map — it reads " +
                          "exactly that map, so a miss is the two disagreeing about what was learned");
        DCHECK(typeof _kEntry.source === "string",
               "an API-key entry carries no source — lib/keys.js stamps the context every key was matched in " +
               "('url', 'header:<name>', 'response_body'), and without it there is no observed place to put " +
               "this key back and the probe would have to invent one");
        if (_kEntry.source === "url") discoverUrl.searchParams.set("key", _k);
        else if (_kEntry.source.startsWith("header:")) headers[_kEntry.source.slice("header:".length)] = _k;
      }
      const fetchFn = makePageFetchFn(tab.tabId, tab.documentId, PAGE_CONTEXT_USER_INITIATED, sender);
      discoverServiceInfo(discoverUrl.toString(), headers, { fetchFn }).then(
        (result) => {
          tab.probeResults.set(`svc:${msg.endpointKey}`, result);
          if (result.scopes?.length) {
            tab.scopes.set(svc, result.scopes);
          }
          mergeToGlobal(tab);
          notifyPopup(tab.tabId);
          sendResponse(result);
        },
      );
      return true;
    }

    case "FETCH_DISCOVERY": {
      const tab = _docFromMsg(msg);
      if (!tab) { sendResponse(null); return; }
      /* THE HOSTNAME IS ONE THE PAGE ACTUALLY REACHED, NEVER `${service}.googleapis.com`. That fallback was
         here and it invented an address no code computed — §RUN, DON'T MATCH — so a service with no learned
         endpoint would have sent this zone probing a host the bundle never named. A caller that names no
         hostname has nothing to discover, and that ABSENCE IS THE ANSWER rather than a hole to fill.
         THE SECOND LOOKUP IS DELETED, AND IT IS THE SAME DEFECT AS THE FIRST ONE WEARING A NARROWER SCOPE.
         `msg.hostname || (ep && ep.host)` walked `tab.endpoints` for an endpoint of this service and took the
         FIRST one — which is precisely the computation lib/popup-discovery.js has already done: its
         `_discServices` records `hostname: ep.host` from the first endpoint of each service, renders the
         Fetch button ONLY when that hostname exists, and `_discAction` posts it as `hostname: ds.host`. So
         this was ONE FACT ANSWERED FROM TWO PLACES for one agent, and the copy here could only ever run in a
         state its own producer cannot create — the button that mints this message does not exist without a
         hostname. A second copy of a derivation is how the FIRST version of this line came to take an
         unrelated service's host, and re-deriving it here is how it would come back.
         SO THE MESSAGE IS ASKED AND NOTHING ELSE IS. An absent hostname states what the panel already states
         in words beside the missing button — "no endpoint of this service was learned here, so there is no
         host of its own to fetch a document from" — and this handler answers `null`, which is that same
         sentence in the reply. It is a REFUSAL and not a DCHECK because the shape is composable by a caller
         that has no button to press (testing/popup_handlers.cjs posts exactly that message, deliberately, to
         see this `null`), and because answering `null` is a true statement about a service with no host. */
      const hostname = typeof msg.hostname === "string" && msg.hostname !== "" ? msg.hostname : null;
      if (hostname === null) { sendResponse(null); return; }
      const apiKeys = collectKeysForService(tab, msg.service, hostname);
      /* NO `ep.apiKey` LIMB. An endpoint record has no such field (lib/merge.js, its only producer, writes
         none), so it added undefined to the candidate list on every call. */
      if (msg.apiKey && !apiKeys.includes(msg.apiKey)) apiKeys.push(msg.apiKey);
      /* NO SEED AND NO SEED METHOD — this command names a service, and the seed that named it is already on
         the stored record (lib/discovery-probe.js reads `currentStatus?.seedUrl` for exactly this caller). The
         GRADE is what this call adds: it is the button's, so the candidate GETs are operator sends as the
         page, and the error-probe tail is permitted to fire. */
      fetchDiscoveryForService(tab.documentId, msg.service, hostname, apiKeys, undefined, undefined,
                               PAGE_CONTEXT_USER_INITIATED, sender).then(
        () => {
          sendResponse(serializeTabData(tab));
        },
      );
      return true;
    }

    case "CLEAR_TAB": {
      // The main Clear button: delete ALL extension data and stop ALL work.
      (async function () {
        /* 1. STOP ALL WORK FIRST — drop every live engine out of the host pool, reject the documents still
              waiting for a slot, and empty the cross-session frontier's IndexedDB, so nothing in flight and
              nothing parked can repopulate what step 2 wipes. The `try {} catch (e) {}` around this is gone
              with the reason it existed: the bridge answered AST_CLEAR "unknown type" and this swallowed the
              refusal, so for as long as it shipped the Clear button stopped nothing at all and the engines
              merged their findings straight back into the store the user had just emptied. */
        const _cleared = await sendToOffscreen({ type: "AST_CLEAR" });
        DCHECK(!!(_cleared && _cleared.success),
               "AST_CLEAR did not succeed — the Clear button's whole contract is that no work survives it, " +
               "and continuing to the wipe with engines still running repopulates the store as it is emptied");
        // 2. Global findings + the persisted gapiStore (cleared inside clearGlobalStore).
        await clearGlobalStore();
        /* 3. Every LEARNED fact in the per-document views + the in-memory logs, so the next navigation starts
              from a genuinely empty slate. `state.docs.clear()` stood here: it also deleted the BROWSER-STATED
              IDENTITY of documents that are still open, and identity is what every learner resolves its writes
              through — the first request after a Clear would arrive for an unregistered document, which is a
              DCHECK. `_clearDocLearning` empties the learned half and keeps the fact half (offscreen-brain.js). */
        _clearDocLearning();
        globalRequestLog = [];
        _scriptBuffers.clear();
        _wsConnState.clear();
        sendResponse({ ok: true });
      })();
      return true;   // async sendResponse
    }

    /* NO GET_ANALYSIS_OPTS / SET_ANALYSIS_OPTS. They read and wrote an `analysisOpts` IDB record for two
       popup controls whose value was then dispatched to a bridge that answered "unknown type" — refused
       inside a catch, so the user's setting reached nothing and said nothing. The controls are deleted (see
       popup.html): the hot working set is bounded by resident WASM memory rather than a user-set instance
       count, and a wall-clock throttle over the cooperative quantum is a step cap. */

    case "CLEAR_LOG": {
      // Request logs live in-memory only now (session storage layer removed
      // — the offscreen document's stable lifetime makes the mirror moot).
      // Clearing the in-memory array IS the operation.
      if (msg.clearAll) {
        globalRequestLog = [];
      } else {
        if (tabId == null) return;
        globalRequestLog = globalRequestLog.filter(function (r) { return r.tabId !== tabId; });
      }
      sendResponse({ ok: true });
      return;
    }

    case "GET_TAB_LIST": {
      // Closed tabs' documents stay in state.docs (d.closed=true) so one pass
      // covers live AND closed entries.
      // Roll up the documentId-keyed docs into one row per tab (the network tab
      // filters by tab purely in the UI). A tab is "closed" only once ALL its
      // documents are; title/url come from the main-frame document.
      // Count from the GLOBAL log (grouped by tabId); enrich title/url/closed
      // from the tab's documents (a tab whose documents predate this offscreen
      // leaves its log entries but no identity, so it degrades to "Tab N").
      const _byTab = new Map();
      for (const r of globalRequestLog) {
        if (r.tabId == null) continue;
        let row = _byTab.get(r.tabId);
        if (!row) { row = { tabId: r.tabId, title: "", url: "", count: 0, closed: false }; _byTab.set(r.tabId, row); }
        row.count++;
      }
      _byTab.forEach((row, tid) => {
        const docs = docsForTab(tid);
        if (docs.length) {
          const main = docs.find((dd) => dd.frameId === 0) || docs[0];
          row.url = main.url || row.url; row.title = main.title || row.title;
          row.closed = docs.every((dd) => !!dd.closed);
        }
      });
      const tabs = [];
      _byTab.forEach((r) => tabs.push({ tabId: r.tabId, title: r.title || ("Tab " + r.tabId), url: r.url, count: r.count, closed: r.closed }));
      sendResponse(tabs);
      return;
    }

    case "GET_ALL_LOGS": {
      const result = {};
      const filter = msg.filter; // "all" | tabId (number)
      // Aggregate per tab across its documents; each entry keeps its own
      // documentId/frameId for the popup's per-frame sub-views.
      for (const ent of globalRequestLog) {
        if (ent.tabId == null) continue;
        if (filter !== "all" && filter !== ent.tabId) continue;
        let r = result[ent.tabId];
        if (!r) { r = { meta: { title: "", url: "", closed: false }, requestLog: [] }; result[ent.tabId] = r; }
        r.requestLog.push(ent);
      }
      for (const tid in result) {
        const docs = docsForTab(Number(tid));
        if (docs.length) {
          const main = docs.find((dd) => dd.frameId === 0) || docs[0];
          result[tid].meta.url = main.url || result[tid].meta.url;
          result[tid].meta.title = main.title || result[tid].meta.title;
          result[tid].meta.closed = docs.every((dd) => !!dd.closed);
        }
        if (!result[tid].meta.title) result[tid].meta.title = "Tab " + tid;
      }
      sendResponse(result);
      return;
    }

    /* THE ONE ANSWER ON THIS SEAM THAT NO STORE DOOR STANDS IN FRONT OF. Every other map the popup renders
       reaches it through lib/serialize.js, which now asks lib/store-record.js's question as it projects; this
       one is read STRAIGHT off the live map, so between lib/discovery-probe.js pushing a drift record and
       lib/popup-discovery.js printing it there was nothing at all. `_serializeGlobalStore` asserts the same
       shape — on the IndexedDB path, at the next save, which is after this reply has already been drawn — so
       for the population that matters here (a change recorded in THIS session) the save door is late rather
       than absent, and late is what the panel was compensating for with two DCHECKs of its own and a
       `rec.fetchUrl || ""`. The question is asked once, here, where the record leaves the zone that made it. */
    case "GET_DISCOVERY_CHANGES": {
      for (const [svc, hist] of globalStore.discoveryChanges) {
        checkStoreRecord("discoveryChanges", svc, hist,
                         "lib/popup-handlers.js answering GET_DISCOVERY_CHANGES off globalStore, service " +
                         JSON.stringify(svc));
      }
      sendResponse(Object.fromEntries(globalStore.discoveryChanges));
      return;
    }

    /* THE ENGINE'S OWN RUN RECORD, WHICH NO HUMAN SURFACE HAS EVER SHOWN. solver/result.c emits eight cost
       counters in ONE snprintf, bridge.js `resultDocumentRefusal` checks every one of them field-for-field,
       and `linesToAnalysis` writes one record per run onto `self._engineLog` — and grep found exactly one
       reader for that array, `self.rendererPoolProbe`, which has no caller anywhere in this extension or in
       testing/. So the ONLY observable that the single BFS context-switches, forks and pumps jobs rather
       than running its flows FIFO — plus what each run LEARNED and what it PARKED for the next session —
       was computed, asserted, stored, and then read by nothing. That is the mirror of a defaulted field:
       not a value nobody notices is wrong, a value nobody sees at all.

       IT CROSSES VERBATIM, BECAUSE THE RECORD HAS TWO SHAPES AND THEY MUST NOT BE NORMALISED. A run that
       produced an @RESULT document carries the eight counters plus endpoints/sinks/park/resumed; a run that
       crashed carries `run`, `resumed` and `url` and NO counters at all — bridge.js's own comment
       says why, and it is this rule: nothing may compute a rate, a delta or a total out of a run that never
       reported one, because seven zeroes read as "the engine ran and did nothing", which is a finding. So
       this hands the reader the records as they are and lets the view say which shape each one is.
       AND EVERY ROW IS ONE RUN, WHICH IT DID NOT USED TO BE. A partial snapshot every 750 ms appended its own
       row, so this slice of eight was routinely eight snapshots of ONE analysis; `run` on the record is what
       tells a snapshot from a finished run, and bridge.js gives each run a single row that its partials
       rewrite. Eight rows is now eight runs. */
    case "GET_ENGINE_RUNS": {
      DCHECK(Array.isArray(self._engineLog),
             "there is no _engineLog array in this document — bridge.js declares it at load (never on first " +
             "use, deliberately), so its absence is that file not having run here, and answering [] would " +
             "report 'no engine has run yet' for a bridge that is not present at all");
      sendResponse(self._engineLog.slice(-8));
      return;
    }

    /* THE LEVEL-1 ORDER — what the host was ranking its live instances and its non-resident work items BY at
       the end of the last scheduler round. The run records above are LEVEL-2's surface (each carries the
       engine's own `_wfq`, the order WITHIN one document); this is the order ACROSS documents, and no result
       document can ever carry it because Level-1 is composed entirely in bridge.js out of `engineWeight` per
       hot instance and `level1Index` per waiting address and cold row — no engine can see another engine.
       Until this command existed the only thing that had ever recorded that order was nothing at all, which
       is how a rank frozen at the constant 1.0 for every waiting document survived being shipped.
       IT CROSSES VERBATIM AND `null` IS AN ANSWER. bridge.js declares `_level1` at load, so `undefined` here
       is that file not present (asserted) and `null` is the honest statement that no round has completed —
       three facts, and a `|| {}` at either end would make all three read as an order of zeroes. */
    case "GET_HOST_ORDER": {
      DCHECK("_level1" in self,
             "there is no _level1 record in this document — bridge.js declares it at load beside _engineLog " +
             "(never on first use, deliberately), so its absence is that file not having run here, and " +
             "answering null would report 'the scheduler has taken no round' for a host that is not present");
      sendResponse(self._level1);
      return;
    }

    /* THE FRONTIER'S SHARE OF THIS PERSON'S DISK — read and set through the ONE entry into the host
       (`astDispatch`), never by reaching into bridge.js's own state from here. The two commands are one case
       because they are one question: setting a share answers with the share that is now in force, so a popup
       that sets 0 and is told 0 knows the setting landed, and there is no separate read to disagree with it.
       `bytes` is passed through UNCOERCED. The popup sends a number; anything else is that surface broken,
       and the bridge asserts it at the edge that acts on it rather than this relay inventing a plausible one
       — a share silently rounded here would be a setting the user made and the store never saw. */
    case "FRONTIER_SHARE": {
      DCHECK(typeof self.astDispatch === "function",
             "the trusted zone has no astDispatch to ask the frontier's share of — it is the ONE entry to the " +
             "host, so its absence is bridge.js not having loaded in this document and the popup would be " +
             "shown a storage setting that governs nothing");
      const reply = await self.astDispatch({ type: "AST_FRONTIER_SHARE", bytes: msg.bytes });
      DCHECK(reply && reply.success === true && reply.result && typeof reply.result.share === "number",
             "the host answered the frontier-share command with something other than the share now in force " +
             "— the popup renders this number as the user's own setting, and a missing one would render as a " +
             "control showing a value nothing is using");
      sendResponse(reply.result);
      return;
    }

    /* This extension's third-party-cookie setting and its per-site exception, read and set through the one
       entry into the host. The relay forwards exactly the fields the command has. */
    case "THIRD_PARTY_COOKIES": {
      DCHECK(Object.keys(msg).every((k) => ["type", "initiator", "subject", "allowed", "exception"].indexOf(k) >= 0),
             "the third-party-cookie message carries a field this relay does not forward");
      const reply = await self.astDispatch({ type: "AST_THIRD_PARTY_COOKIES", initiator: msg.initiator,
                                             subject: msg.subject, allowed: msg.allowed, exception: msg.exception });
      DCHECK(reply && reply.success === true && reply.result && typeof reply.result.allowed === "boolean" &&
             typeof reply.result.defaultAllowed === "boolean" &&
             (reply.result.site === null || typeof reply.result.site === "string") &&
             (reply.result.exception === null || typeof reply.result.exception === "string") &&
             (reply.result.persistError === null || typeof reply.result.persistError === "string"),
             "the host answered the third-party-cookie command without the setting now in force");
      sendResponse(reply.result);
      return;
    }

    /* The attacker's site a live verify opens pages under, read and set (with its one check send) through the one
       entry into the host. The relay forwards exactly the fields the command has. */
    case "ATTACKER_SITE": {
      DCHECK(Object.keys(msg).every((k) => ["type", "initiator", "site"].indexOf(k) >= 0),
             "the attacker-site message carries a field this relay does not forward");
      const reply = await self.astDispatch({ type: "AST_ATTACKER_SITE", initiator: msg.initiator, site: msg.site });
      DCHECK(reply && reply.success === true && reply.result &&
             (reply.result.record === null || self.attackerSiteRecordIs(reply.result.record)) &&
             (reply.result.refusal === null || typeof reply.result.refusal === "string") &&
             (reply.result.persistError === null || typeof reply.result.persistError === "string"),
             "the host answered the attacker-site command without the record now in force");
      sendResponse(reply.result);
      return;
    }

    /* The frame's CSP verdict on the request the Send panel will send, asked of the engine instance holding
       that document through the host's one entry. It informs the person and refuses nothing: the send is their
       explicit act. */
    case "SEND_PANEL_POLICY": {
      DCHECK(typeof self.astDispatch === "function",
             "the trusted zone has no astDispatch to ask a request policy of — bridge.js did not load here");
      DCHECK(typeof msg.documentId === "string" && msg.documentId !== "" && typeof msg.url === "string",
             "SEND_PANEL_POLICY arrived with no documentId or no URL — the Send panel states both");
      const reply = await self.astDispatch({ type: "AST_REQUEST_POLICY", documentId: msg.documentId, url: msg.url });
      DCHECK(reply && reply.success === true && reply.result && typeof reply.result.verdict === "string" &&
             typeof reply.result.directive === "string" &&
             (reply.result.verdict === "refused") === (typeof reply.result.reason === "string"),
             "the host answered a request-policy question with something other than {verdict, directive}, " +
             "and a `reason` exactly on the refused verdict");
      sendResponse(reply.result);
      return;
    }

    /* THE PER-ORIGIN EXPLORATION WIDENING — read and set through the ONE entry into the host, exactly as
       the frontier's share is, and for the same reason: the decision lives in lib/safe-fetch.js and this is a
       relay carrying a person's answer to it. One case because it is one question — a grant answers with the
       list now IN FORCE and with what a forced data request at the subject is answered with, so a surface
       that grants and is told the refusal is gone knows the grant landed and there is no separate read to
       disagree with it.
       THE PRINCIPAL IS RE-ASSERTED HERE. The router already refused anything whose `sender.origin` is not
       this extension's, and that is the whole authorization for every command in this switch — but this one
       hands a person's sentence to the network policy, so the premise is stated at the site that relies on
       it rather than left as a fact about which function calls which. A web renderer never reaches this
       function at all; a SANDBOXED extension page (`renderer.html` — and `poc-sandbox.html` until it was
       deleted, both named in
       manifest.json) carries the opaque `"null"` origin and is refused by the same equality.
       `initiator` IS PASSED THROUGH AND NEVER SUPPLIED. It is the grade that says a HUMAN did this, and a
       relay that manufactured it would be answering the question the grade exists to ask. The bridge CHECKs
       it; an absent one takes the refusing arm there, which is why nothing here defaults it. */
    case "EGRESS_POLICY": {
      DCHECK(sender && sender.origin === EXTENSION_ORIGIN,
             "the egress-widening command arrived from `" + String(sender && sender.origin) + "` rather than " +
             "from this extension's own origin — the router gates this whole surface on that equality " +
             "(SECURITY.md, document→document), so reaching here otherwise is that gate having been widened " +
             "and a page would be one message away from permitting itself the requests this table refuses");
      DCHECK(typeof self.astDispatch === "function",
             "the trusted zone has no astDispatch to carry this person's egress sentence to — it is the ONE " +
             "entry to the host, so its absence is bridge.js not having loaded in this document and the " +
             "popup would show a permission control that permits nothing");
      /* EVERY COMMAND THE SURFACE MAY SEND IS FORWARDED FROM ONE DECLARATION, AND A FIELD THIS RELAY DOES
         NOT KNOW ABORTS RATHER THAN BEING DROPPED. A relay that names its fields by hand has a hole for
         every command nobody remembers, and the hole is SILENT AT THE FAR END: the popup composes the field,
         this frame drops it, the bridge's arm for it tests `!== undefined` and never runs, `changed` comes
         back false, and the person watches their own checkbox revert against a re-render of the very table
         they tried to change — no crash, no diagnostic, and a control that reads as having refused them.
         THAT IS NOT HYPOTHETICAL AND IT IS WHY THIS IS A DECLARATION RATHER THAN A THIRD ARGUMENT. `permit`
         — the per-signal door, which is the whole of CLAUDE.md §AND-THAT-ABSOLUTE-IS-RETIRED-BY-THE-PROJECT-
         OWNER's "the person decides which combinations their origin allows" — was composed by popup.js's
         `renderEgressPolicy`, refused by nothing, and dropped HERE. Every per-signal row this surface renders
         was therefore INERT: a person could permit an origin's every value with `Allow all` or take the whole
         origin back with `Revoke`, and could say nothing in between. The registry rows, the checkboxes,
         `safeFetchSignalUsable`, `safeFetchPermit`, the bridge's `msg.permit` arm and all four of its asserts
         were built and every one of them correct; ONE FIELD ON ONE RELAY was the whole of it. That is
         CLAUDE.md §A-FIELD-A-CONSUMER-DEFAULTS exactly — a name WRITTEN somewhere and READ nowhere, with an
         absent key standing in for the answer — and its second half held too: the bridge arm's body was dead,
         so nothing downstream ever missed what it would have written.
         THE DRIFT DIRECTION IS WHY THE REFUSAL IS OWED HERE AND NOT ONLY AT THE BRIDGE. `_SAFEFETCH_OPTIONS`
         one file over can be a closed set because a field added to that body and forgotten in the list aborts
         on its AUTHOR'S own first call. Here it is the reverse: a command added to popup.js and to bridge.js
         and forgotten in this list is dropped at the one frame neither author is looking at, and the failure
         belongs to a PERSON clicking a box. So the list is the thing that forwards, and an unknown field is
         an abort at the author's own first click rather than a silence at somebody else's.
         THE ENVELOPE IS DECLARED BESIDE THE COMMANDS BECAUSE THE ASSERT HAS TO TELL THEM APART: `type`,
         `initiator` and `subject` are stated on EVERY message of this kind and are not commands, and a rule
         that knew only the commands would abort on all three. It is a DCHECK for this file's own
         discriminator — release still PROCEEDS, dropping the unknown field exactly as it is dropped today,
         which is the conservative arm because a command not forwarded is a permission not made. */
      const _EGRESS_ENVELOPE = ["type", "initiator", "subject"];
      const _EGRESS_COMMANDS = ["grant", "revoke", "permit"];
      const _egressCmd = { type: "AST_EGRESS_POLICY", initiator: msg.initiator, subject: msg.subject };
      for (const k of Object.keys(msg)) {
        DCHECK(_EGRESS_ENVELOPE.indexOf(k) >= 0 || _EGRESS_COMMANDS.indexOf(k) >= 0,
               "the egress-policy message carries the field `" + k + "`, which this relay neither states nor " +
               "forwards — so it would be DROPPED IN SILENCE, the bridge's arm for it would never run, and " +
               "the surface that sent it would re-render the unchanged table while the person read their own " +
               "control as having refused them. Add it to the COMMAND list if it is a sentence a person can " +
               "issue about the table, or to the ENVELOPE if it is a fact about the message; what may not " +
               "happen is a third place that decides which fields cross");
        if (_EGRESS_COMMANDS.indexOf(k) >= 0) _egressCmd[k] = msg[k];
      }
      const reply = await self.astDispatch(_egressCmd);
      DCHECK(reply && reply.success === true && reply.result && Array.isArray(reply.result.origins),
             "the host answered the egress command without the list of origins now in force — the popup " +
             "renders that list as the person's own standing permissions, and a missing one would render as " +
             "a surface reporting that nothing has ever been permitted");
      sendResponse(reply.result);
      return;
    }

    case "GET_ENDPOINT_SCHEMA": {
      // GLOBAL — keyed by endpointKey/service against the cumulative store,
      // never per-tab/document (only the network-stream log is per-tab).
      const result = resolveEndpointSchema(
        msg.endpointKey,
        msg.service,
        msg.methodId,
      );
      sendResponse(result);
      return;
    }

    case "SEND_REQUEST": {
      _checkSendPanelRequest(msg, "SEND_REQUEST");
      const _srdoc = _docFromMsg(msg);
      if (!_srdoc) { sendResponse({ error: "no document for request" }); return; }
      executeSendRequest(_srdoc.documentId, msg, sender).then((result) => {
        sendResponse(result);
      });
      return true;
    }

    case "SEND_IDENTITY_PREVIEW": {
      // The Send panel's identity rows (lib/popup-send.js renderSendIdentity), over the fields SEND_REQUEST sends.
      DCHECK(typeof msg.url === "string" && typeof msg.httpMethod === "string" && msg.httpMethod !== "" &&
             !!msg.requestInit && ["credentials", "mode", "referrer", "referrerPolicy"].every((k) =>
               msg.requestInit[k] === null || typeof msg.requestInit[k] === "string") &&
             safeFetchStatedShape(msg.stated),
             "SEND_IDENTITY_PREVIEW arrived without the url, method, requestInit and stated {origin, referer, " +
             "jar} the Send panel's send would carry, so the preview would describe another request");
      const _ipdoc = _docFromMsg(msg);
      if (!_ipdoc) { sendResponse({ error: "no document for request" }); return; }
      operatorIdentityPreview(sender, _ipdoc.tabId, _ipdoc.documentId, msg.url, msg.httpMethod, msg.requestInit,
                              msg.stated).then(sendResponse);
      return true;
    }

    case "SEND_JAR_DOMAIN": {
      // The frames whose jars and origins the Send panel offers (lib/popup-send.js loadSendJarDomain).
      operatorJarDomain(sender).then((list) => { checkJarDomain(list, "SEND_JAR_DOMAIN"); sendResponse(list); });
      return true;
    }

    case "WS_SEND_MSG": {
      if (tabId == null) return;
      // documentId-ONLY routing: a frameId is reused across navigations and
      // could resolve to a DIFFERENT origin; with no target option,
      // tabs.sendMessage would broadcast to every frame. No documentId → refuse.
      if (!msg.documentId) { sendResponse({ error: "blocked: no documentId" }); return true; }
      /* `binary: false` IS THIS RELAY'S OWN STATEMENT, NOT A DEFAULT OF THE REQUEST. It read
         `msg.binary || false`, and no producer has ever written `binary` on the way in: the send panel's
         only WS payload (lib/popup-console.js) carries type/tabId/channelId/data/documentId/frameId, and
         `data` is the textarea's string. So the `||` was reading a name nobody writes and manufacturing
         the value that name would have carried — the shape that makes a MISSING capability and a present
         one that always answers "text" the same bytes. The capability is missing and this says which:
         the WS console composes TEXT frames only, because it has no control that produces anything else.
         AND THE ASSERTION IS WHAT KEEPS THAT TRUE. content.js DCHECKs `typeof msg.binary === "boolean"`
         on the far side because the flag decides whether the MAIN world base64-decodes the payload, so
         the day this panel gains a binary control, a flag relayed past a line that ignores it would put
         a binary frame's base64 on the wire as literal text — a wrong frame, sent, with nothing to say
         so. Asserting the request carries NONE crashes here instead, at the hop that must learn to
         forward it, which is the whole of what building that control means on this side. */
      DCHECK(!("binary" in msg),
             "a WS_SEND_MSG reached this relay carrying `binary` — the send panel composes text frames " +
             "only, so this hop STATES `binary: false` rather than reading one, and a request that " +
             "carries the flag is a binary-compose control built without teaching this line to pass it " +
             "through to content.js, which base64-decodes on exactly that flag");
      var _wsOpts = { documentId: msg.documentId };
      swRpc("tabs.sendMessage", tabId, {
        type: "WS_SEND_MSG",
        wsId: msg.channelId,
        data: msg.data,
        binary: false,
      }, _wsOpts).then(() => sendResponse({ ok: true }))
        .catch((err) => sendResponse({ error: err.message }));
      return true;
    }

    case "WS_GET_STATUS": {
      if (tabId == null) return;
      const conn = _findWsConn(tabId, msg.channelId);
      // Also return the messages array for the WS console
      let messages = [];
      if (conn) {
        const entry = _findLogEntry(tabId, msg.channelId, "websocket");
        if (entry) messages = entry.messages || [];
      }
      sendResponse({
        readyState: conn ? conn.readyState : 3,
        url: conn?.url || null,
        messages: messages,
      });
      return;
    }

    case "PM_SEND_MSG": {
      if (tabId == null) return;
      // documentId-ONLY routing (no frameId fallback — reused across navs / origins).
      if (!msg.documentId) { sendResponse({ error: "blocked: no documentId" }); return true; }
      /* THE WILDCARD IS NOT A TARGET THIS SURFACE SENDS. The send panel refuses a channel whose page-claimed
         source origin is not a real one (lib/popup-console.js) rather than addressing the reply to `*`, so a
         `*` or an empty target arriving here is that refusal having been bypassed — and the payload is a
         human-typed one going into whatever document holds that window. */
      DCHECK(typeof msg.targetOrigin === "string" && msg.targetOrigin !== "" && msg.targetOrigin !== "*",
             "PM_SEND_MSG was asked to reply to `" + msg.targetOrigin + "` — a postMessage the operator typed " +
             "is addressed to ONE origin, and the wildcard delivers it to whichever document the target " +
             "window holds by the time it lands");
      /* THE PAYLOAD IS ASSERTED HERE BECAUSE IT IS RELAYED *AND* LOGGED, AND THOSE TWO READS DISAGREED.
         content.js already DCHECKs `typeof msg.data === "string"` at the far end of this very relay, so the
         contract exists and is enforced one hop away; this hop forwarded `msg.data` verbatim into it and then
         wrote `msg.data || ""` into the operator's sent-message log. That default cannot help a conforming
         message — the empty string substitutes for itself — and on a BROKEN one it does the one thing a log
         must never do: the far side aborts naming the absent payload while this side records a message body
         of `""` as though the operator had sent one. Asserting here moves the abort to the hop that composed
         the relay, and the log then carries the bytes that were actually sent. */
      DCHECK(typeof msg.data === "string",
             "a PM_SEND_MSG reached this relay with no `data` string — lib/popup-console.js states the " +
             "operator's typed payload on every one, so an absent one is a message this zone would both " +
             "post as `undefined` and record in the channel log as text the operator never wrote");
      var _pmOpts = { documentId: msg.documentId };
      swRpc("tabs.sendMessage", tabId, {
        type: "PM_SEND_MSG",
        data: msg.data,
        targetOrigin: msg.targetOrigin,
      }, _pmOpts).then(() => {
        // Record sent message in the log entry (intercept.js can't capture outgoing postMessage)
        const entry = _findLogEntry(tabId, msg.channelId, "postmessage");
        if (entry) {
          entry.messages.push({ dir: "sent", time: Date.now(), body: msg.data, base64: false });
          if (entry.messages.length > 200) entry.messages.splice(0, entry.messages.length - 200);
              notifyPopup(tabId);
        }
        sendResponse({ ok: true });
      }).catch((err) => sendResponse({ error: err.message }));
      return true;
    }

    case "PM_GET_STATUS": {
      if (tabId == null) return;
      const entry = _findLogEntry(tabId, msg.channelId, "postmessage");
      sendResponse({
        readyState: 1, // postMessage is always "active"
        messages: entry ? (entry.messages || []) : [],
      });
      return;
    }

    case "MC_SEND_MSG": {
      if (tabId == null) return;
      // documentId-ONLY routing (no frameId fallback — reused across navs / origins).
      if (!msg.documentId) { sendResponse({ error: "blocked: no documentId" }); return true; }
      /* Same assertion as PM_SEND_MSG one case up, for the same reason and against the same far-side DCHECK
         in content.js: this hop both forwards the payload and writes it into the channel log, and only the
         log carried a `|| ""` — so a port message the trusted zone composed without one was posted as
         `undefined` and recorded as the empty string. */
      DCHECK(typeof msg.data === "string",
             "an MC_SEND_MSG reached this relay with no `data` string — lib/popup-console.js states the " +
             "operator's typed payload on every one, so an absent one is a port message this zone would both " +
             "post as `undefined` and record in the channel log as text the operator never wrote");
      var _mcOpts = { documentId: msg.documentId };
      swRpc("tabs.sendMessage", tabId, {
        type: "MC_SEND_MSG",
        channelId: msg.channelId,
        data: msg.data,
      }, _mcOpts).then(() => {
        const entry = _findLogEntry(tabId, msg.channelId, "msgchannel");
        if (entry) {
          entry.messages.push({ dir: "sent", time: Date.now(), body: msg.data, base64: false });
          if (entry.messages.length > 200) entry.messages.splice(0, entry.messages.length - 200);
              notifyPopup(tabId);
        }
        sendResponse({ ok: true });
      }).catch((err) => sendResponse({ error: err.message }));
      return true;
    }

    case "MC_GET_STATUS": {
      if (tabId == null) return;
      const entry = _findLogEntry(tabId, msg.channelId, "msgchannel");
      sendResponse({
        readyState: 1, // port is active once transferred
        messages: entry ? (entry.messages || []) : [],
      });
      return;
    }

    case "BUILD_REQUEST": {
      /* THE SAME RECORD AS SEND_REQUEST, so the same one assertion — the two commands differ only in what
         happens to the request, not in what one is. It is asked HERE, at the one place both arrive, rather
         than inside each consumer, so a third consumer of this record cannot be added without it. */
      _checkSendPanelRequest(msg, "BUILD_REQUEST");
      // GLOBAL — build/export reads the cumulative store by endpointKey/service,
      // never per-tab/document.
      buildExportRequest(msg).then((result) => {
        sendResponse(result);
      });
      return true;
    }

    // EXPLOIT_PROBE_START: kick off an exploitability probe and return
    // the session id immediately. Caller polls EXPLOIT_PROBE_STATUS to
    // observe progress + results. Split from the "run to completion"
    // shape so a popup button can start a probe, let the popup close,
    // and retrieve results later without losing them.
    case "EXPLOIT_PROBE_START": {
      try {
        const session = await startExploitProbe(msg);
        // Return the EXACT PoC JS so the popup displays AND the sandbox runs the
        // one artifact.
        // `pocWhy` is the OTHER answer and it was being dropped here: when the source's engine-declared
        // delivery is one this zone cannot PERFORM (a planted cookie, an attacker-served referrer, a
        // user-supplied file), there is no pocJs and the reason is the whole content of the reply. Without
        // it the popup could only say "no pocJs", which reads as a broken build rather than as the
        // mechanism it actually is.
        // EXACTLY ONE OF THE TWO IS A STRING — startExploitProbe asserts that pairing where it builds the
        // session, so the panel never has to ask which half is missing. `error` is NOT on this reply: it
        // named a session field nothing has ever written, and the catch below owns that name for the one
        // thing it does mean here (a probe that could not be started at all).
        DCHECK(typeof session.pocJs === "string" ? session.pocWhy === null : typeof session.pocWhy === "string",
               "EXPLOIT_PROBE_START has neither a PoC nor a reason to answer with — buildLiveDelivery states " +
               "one of the two on every arm, so this reply would render as a broken build for a finding whose " +
               "breakout is fire-verified");
        /* WHERE THE OPEN WILL GO, stated before the person's click that opens it: the attacker page this zone
           names and the victim address it delivers to. Read again at the open, which names its own. */
        await _attackerSiteReady;
        const page = session.pocJs === null ? null : _attackerPageAddress(session);
        sendResponse({ success: true, sessionId: session.marker, pocJs: session.pocJs,
                       pocWhy: session.pocWhy,
                       attackerPageUrl: page !== null && "url" in page ? page.url : null,
                       attackerPageWhy: page !== null && "why" in page ? page.why : null,
                       targetUrl: session.expect === null ? null : session.expect.url,
                       /* The person's steps and the steps after which the attacker page posts again. */
                       acts: session.acts,
                       postsAfter: session.laterPosts.map(function (p) { return p.after; }) });
      } catch (e) {
        RETHROW_FATAL(e);   // an invariant abort is never reported as a probe that failed to build
        sendResponse({ error: (e && e.message) || String(e) });
      }
      return true;
    }

    /* EXPLOIT_PROBE_ARM: open the attacker document and arm its Run button. A SEPARATE COMMAND FROM START, and
       the split is about what each one DOES rather than about round trips: START builds a delivery and touches
       nothing outside this zone, while this one OPENS A TAB — an outward act — so a session whose delivery could
       not be built refuses here without a tab ever having appeared.
       IT REPLACES THE POPUP CREATING AN IFRAME, and the payload no longer reaches the popup at all: the
       offscreen already holds `ses.pocJs` and hands it straight to the service worker's named injector, so the
       one artifact the engine fire-verified is the one that runs and it crosses one boundary fewer.
       A SESSION WITH NO PoC IS REFUSED WITH ITS OWN REASON. `pocWhy` is the positive statement of a delivery
       mechanism this zone cannot perform, and arming a button for it would put a Run control in front of a
       person for a payload that does not exist. */
    case "EXPLOIT_PROBE_ARM": {
      const ses = msg.sessionId ? _probeSessions.get(msg.sessionId) : null;
      if (!ses) { sendResponse({ error: "session not found or expired" }); return; }
      if (typeof ses.pocJs !== "string" || !ses.pocJs) {
        sendResponse({ error: "this session has no PoC to arm — " + (ses.pocWhy || "and no reason was stated, "
                               + "which is buildLiveDelivery's pairing broken rather than a mechanism") });
        return;
      }
      const act = personVerifyAct(msg, sender);
      if (act === null) {
        sendResponse({ error: "the attacker page opens only from your click on the Verify surface, and this ask " +
                              "carried no user activation" });
        return;
      }
      armAttackerPage(ses, act).then(function (r) { sendResponse(r); }).catch(function (e) {
        RETHROW_FATAL(e);   // an invariant abort is never reported as a tab that failed to open
        sendResponse({ error: (e && e.message) || String(e) });
      });
      return true;
    }

    // EXPLOIT_PROBE_STATUS: report whether the engine's poc, run against the real page, fired the sink.
    // Correlation is the marker the payload posts to the attacker page, relayed by its witness as PROBE_HIT.
    case "EXPLOIT_PROBE_STATUS": {
      const ses = msg.sessionId ? _probeSessions.get(msg.sessionId) : null;
      if (!ses) { sendResponse({ error: "session not found or expired" }); return; }
      // NO `executed` FIELD. It was `executed: ses.executed || null` — a default over a name NOTHING has ever
      // written: startExploitProbe builds the session with {marker, status, pageUrl, findingId, sourceUrl,
      // sinkName, waitMs, hits, createdAt, expect, pocJs, pocWhy} and the only writer
      // after that is PROBE_HIT, which appends to `hits`. So the field crossed as null on every reply, and the popup read it as a
      // SECOND source of "did the payload fire" — a whole alternate evidence vocabulary that could never
      // answer. Deleted here and at its reader (lib/popup-security.js), per CLAUDE.md §Architecture: a name
      // read somewhere and written nowhere is a broken contract, and the default is what stops it crashing.
      // `hits` is the one evidence channel and it is a real array on every session.
      /* `pocJs` IS ASSERTED, NOT DEFAULTED, and `null` is its POSITIVE value: startExploitProbe writes it on
         every session from buildLiveDelivery's record, and null means the engine's declared delivery is one
         this zone cannot PERFORM (a planted cookie, an attacker-served referrer, a user-supplied file) — the
         reason travels as `pocWhy` on the START reply. `|| null` could not tell that from a producer that
         stopped writing the field.
         `error` AND `finishedAt` ARE GONE FROM THIS REPLY. Both were `|| null` over session fields written
         exactly once, to null, and never again by anything: this session has no terminal transition at all,
         so neither could ever carry a value. `error` was the worse of the two — the reply already uses that
         name for "session not found or expired" (above), which the poller reads as a reason to keep polling,
         so a session-level error crossing under it would have been read as an expired session. */
      DCHECK("pocJs" in ses && (ses.pocJs === null || (typeof ses.pocJs === "string" && ses.pocJs.length > 0)),
             "a probe session carries no usable pocJs — startExploitProbe writes buildLiveDelivery's answer " +
             "on every session it stores, so an absent field is that producer having stopped and an empty " +
             "string is a delivery that was built out of nothing");
      DCHECK("ran" in ses,
             "a probe session carries no `ran` field — startExploitProbe declares it as null on every session " +
             "and the POC_RAN relay is its only writer, so its absence is that declaration having been dropped " +
             "and would make `no attacker document has reported a run` indistinguishable from a broken relay");
      DCHECK(Array.isArray(ses.hits),
             "a probe session carries no hits array — it is created with hits:[] and PROBE_HIT only ever " +
             "appends to it, so its absence is the one evidence channel this reply has being unreadable");
      /* `delivered` IS THE PREMISE THE STRONGEST VERDICT RESTS ON, so it crosses on every reply and `null` is
         its POSITIVE value: _recordProbeDelivery latches it from the browser's commit of a document the attacker
         tab made at the delivered address, so null MEANS no such document has committed yet. The popup used to take that premise from the attacker sandbox's reading of `window.open`'s
         completion value, which HTML §7.2.2.1 "Opening and closing windows" returns null at four of its
         nineteen top-level steps — three of them AFTER step 15's navigate — so a delivery that happened
         reported as one that never did. `deliveredNearMiss` travels beside it because the two together are
         what separate a run in which no document arrived from one in which a top-level document of that
         origin arrived at another address; a reply carrying only the first would leave the second silent. */
      /* `ran` IS THE ATTACKER DOCUMENT'S OWN ACCOUNT AND `null` IS ITS POSITIVE VALUE: no attacker document has
         reported evaluating the payload yet. It crosses on every reply because the popup is a document that
         CLOSES — the person has to leave it to click the button in the attacker tab — so the panel cannot hold
         that statement in a variable and must be able to read it back when it is reopened. That is the one
         thing the retired `poc-sandbox.html` iframe got for free by keeping the click inside the popup, and it
         is the cost of moving the attacker page to a real origin.
         IT IS AN EXPLANATION AND NEVER EVIDENCE. `delivered` above is the premise the strongest verdict rests
         on and it is browser-stated; every field of `ran` except `browserStatedOrigin` and `browserStatedUrl`
         is a third-party page's claim, which is why the record carries both halves named for their provenance
         rather than one merged answer. */
      sendResponse({
        success: true, status: ses.status, marker: ses.marker, pageUrl: ses.pageUrl,
        /* The session's own witness marker and the re-fire's divergence reason, null for a re-fire on its path. */
        witnessMarker: ses.witnessMarker, diverged: ses.diverged,
        hits: ses.hits.slice(),
        delivered: ses.delivered,
        deliveredNearMiss: ses.deliveredNearMiss,
        pocJs: ses.pocJs,
        ran: ses.ran,
        acts: ses.acts,
        typed: ses.typed,
        startedAt: ses.createdAt,
      });
      return;
    }

    case "RENAME_FIELD": {
      // GLOBAL per-service edit — never takes a documentId/tabId. The discovery
      // store is global; a rename sets customName=true, which every merge path
      // preserves, so editing the global doc directly persists across later page
      // merges (no mergeToGlobal needed).
      const { service, schemaName, fieldKey, newName } = msg;
      const docEntry = globalStore.discoveryDocs.get(service);
      if (!docEntry || !docEntry.doc) {
        sendResponse({ error: "No discovery document for " + service });
        return;
      }
      const doc = docEntry.doc;

      if (schemaName === "params") {
        // Find method and rename its parameter
        let m = null;
        if (msg.methodId) {
          const match = findMethodById(doc, msg.methodId);
          if (match) m = match.method;
        }

        if (!m) {
          /* THE ADDRESS IS A STATED FACT AND `""` IS ITS DECLARED ABSENCE, so this reads it as one instead
             of handing it to a parser. `|| ""` stood here and could not fire: popup.js states `url` on every
             RENAME_FIELD it sends, so the name is never missing — what the default DID was guarantee the
             throw it looks like it prevents, because URL Standard §6.1 URL class's `new URL(url, base)`
             steps are "Let parsedURL be the result of running the API URL parser on url with base, if given.
             If parsedURL is failure, then throw a TypeError", and the empty string with no base IS a
             failure. This case sits in no try/catch, so that TypeError left `handlePopupMessage` with
             `sendResponse` never called and the popup's awaited rename neither applied nor refused.
             `currentRequestUrl` is `""` whenever no request is selected (popup.js initializes and resets it
             to exactly that), which is not a broken producer — it is the panel stating there is no address
             to calculate a method from, and the `else` below already answers that.
             THE VALUE IS THIRD-PARTY EVEN WHEN NON-EMPTY, so an unparseable one is refused rather than
             asserted: popup.js composes it as `rootUrl + servicePath + pathTemplate` out of a published
             discovery document, and its own comment there records that those address fields are the
             document's and their absence is "not a broken producer of ours to DCHECK". The SHAPE is ours
             and is asserted; the bytes are a service's and are refused, which is lib/field-def.js's split. */
          DCHECK(typeof msg.url === "string",
                 "a RENAME_FIELD reached this handler with no `url` string — popup.js states " +
                 "`currentRequestUrl` on every one of them (as `\"\"` when no request is selected), so an " +
                 "absent one is that producer having stopped stating the address this fallback resolves");
          const _renameUrl = URL.canParse(msg.url) ? new URL(msg.url) : null;
          if (_renameUrl !== null) {
            const { methodName } = calculateMethodMetadata(_renameUrl, service);
            m =
              doc.resources.learned?.methods[methodName] ||
              doc.resources.probed?.methods[methodName];
          }
        }

        if (m && m.parameters?.[fieldKey]) {
          m.parameters[fieldKey].name = newName;
          m.parameters[fieldKey].customName = true;
          sendResponse({ ok: true });
        } else {
          sendResponse({ error: "Parameter not found for rename" });
        }
      } else {
        // Handle schema properties or create virtual schema for raw fields
        if (!doc.schemas) doc.schemas = {};
        if (!doc.schemas[schemaName]) {
          doc.schemas[schemaName] = { id: schemaName, type: "object", properties: {} };
        }

        const schema = doc.schemas[schemaName];
        if (!schema.properties) schema.properties = {};

        if (schema.properties[fieldKey]) {
          const prop = schema.properties[fieldKey];
          prop.name = newName;
          prop.customName = true;
        } else {
          // Create a virtual property for a raw field number
          schema.properties[fieldKey] = {
            id: fieldKey,
            number: parseInt(fieldKey) || null,
            name: newName,
            customName: true,
            type: "any"
          };
        }
        sendResponse({ ok: true });
      }
      return;
    }

    case "EXPORT_OPENAPI": {
      // Per-SERVICE and fully GLOBAL — never takes a documentId/tabId. The
      // discovery store is global; nothing in the popup is per-tab except the
      // network-stream log filter (where tabId/documentId is just log metadata).
      const svc = msg.service;
      const docEntry = globalStore.discoveryDocs.get(svc);
      if (!docEntry?.doc) {
        sendResponse({ error: "No discovery document found for " + svc });
        return;
      }
      const openapi = convertDiscoveryToOpenApi(docEntry.doc, svc);
      sendResponse({ ok: true, spec: openapi });
      return;
    }

    case "IMPORT_OPENAPI": {
      // GLOBAL — an imported spec is a user-provided service definition, not a
      // page fetch; it goes straight into the global discovery store (no doc).
      /* THE MESSAGE IS READ AND REFUSED OUTSIDE THE CONVERSION'S `try`, because the two failures are not the
         same failure and one `catch` was answering for both. `convertOpenApiToDiscovery` runs over a JSON
         file the researcher chose, so a throw out of it is a document this converter cannot read — a real
         condition, and "Import failed: <message>" is a true thing to say about it. Whether `msg.spec` is a
         record at all is a question about OUR OWN message, asked and answered here in four refusals that
         each name what is wrong; standing them inside the converter's `try` made every one of them a read
         whose absence the handler had already decided to survive, and would have reported a malformed
         MESSAGE under a sentence about a malformed SPEC.
         IT IS A REFUSAL AND NOT A DCHECK FOR lib/field-def.js's REASON: lib/popup-response.js writes
         `spec: JSON.parse(text)` from a file the researcher picked, so the NAME is always stated and the
         VALUE is third-party — `JSON.parse("null")` and `JSON.parse("3")` are both documents making no
         claim this zone can import, and aborting the trusted zone on them is the one thing an assert must
         never do. */
      const spec = msg.spec;
      if (!spec || typeof spec !== "object") {
        sendResponse({ error: "Invalid OpenAPI spec: not an object" });
        return;
      }
      if (!spec.paths || typeof spec.paths !== "object") {
        sendResponse({ error: "Invalid OpenAPI spec: missing or invalid paths" });
        return;
      }
      // Validate OpenAPI version — only 3.0.x and 3.1.x supported
      if (spec.openapi) {
        if (!/^3\.\d+\.\d+/.test(spec.openapi)) {
          sendResponse({ error: "Unsupported OpenAPI version: " + spec.openapi + ". Only 3.x is supported." });
          return;
        }
      } else if (spec.swagger) {
        // Swagger 2.0 — not supported by convertOpenApiToDiscovery
        sendResponse({ error: "Swagger 2.0 is not supported. Please convert to OpenAPI 3.x first." });
        return;
      }
      try {
        // Determine service name. Prefer the original internal key when
        // it was preserved via the `x-service-key` vendor extension on
        // export — otherwise a UASR-exported spec for a path-prefixed
        // service like "www.google.com/MapsWizUi" would import back
        // under the hostname-only "www.google.com", silently merging
        // unrelated services. Fall back to hostname (for specs from
        // other tools) and finally to info.title.
        let svcName;
        if (spec.info && typeof spec.info["x-service-key"] === "string" &&
            spec.info["x-service-key"].length > 0) {
          svcName = spec.info["x-service-key"];
        }
        if (!svcName && spec.servers?.[0]?.url) {
          try {
            svcName = new URL(spec.servers[0].url).hostname;
          } catch (e) {
            /* OpenAPI spec's `servers[0].url` isn't a valid absolute URL
               (relative or templated like `{protocol}://api/v1`). Fall
               back to spec.info.title below. Surface so a malformed
               spec doesn't silently lose its hostname-based service
               key. */
            console.debug("[brain] OpenAPI servers[0].url parse failed:", e && e.message || e, "url=" + spec.servers[0].url);
          }
        }
        if (!svcName) {
          svcName = (spec.info?.title || "imported")
            .toLowerCase().replace(/[^a-z0-9.]/g, "_");
        }

        // Convert to internal Discovery format
        const sourceUrl = spec.servers?.[0]?.url || "https://" + svcName;
        const doc = convertOpenApiToDiscovery(spec, sourceUrl);

        // Merge with existing doc if present
        const existing = globalStore.discoveryDocs.get(svcName);
        if (existing?.doc) {
          // Merge imported methods into existing doc
          for (const [rName, resource] of Object.entries(doc.resources)) {
            if (!existing.doc.resources[rName]) {
              existing.doc.resources[rName] = resource;
            } else {
              for (const [mName, method] of Object.entries(resource.methods || {})) {
                if (!existing.doc.resources[rName].methods[mName]) {
                  existing.doc.resources[rName].methods[mName] = method;
                }
              }
            }
          }
          // Merge schemas (imported fills gaps, doesn't overwrite)
          for (const [sName, schema] of Object.entries(doc.schemas)) {
            if (!existing.doc.schemas[sName]) {
              existing.doc.schemas[sName] = schema;
            }
          }
        } else {
          // Store as new discovery doc
          var _prevGlobalEntry = globalStore.discoveryDocs.get(svcName);
          const entry = {
            status: "found",
            url: sourceUrl,
            method: "IMPORT",
            apiKey: null,
            fetchedAt: Date.now(),
            doc,
            isVirtual: false,
            /* THE ONE ENTRY WHOSE ABSENT GROUPING IS A FACT ABOUT THE WORLD RATHER THAN ABOUT THIS RECORD.
               `svcName` above is the IMPORTED DOCUMENT's own name — `info.x-service-key`, the host of
               `servers[0].url`, or a slugged `info.title` — so no URL-structure rule classified anything and
               there is no rule to record. That is what `null` MEANS here, and stating it is what lets every
               copier downstream read the absence instead of manufacturing it (lib/discovery-entry.js). */
            grouping: null,
            pageUrls: _prevGlobalEntry?.pageUrls || new Set(),
            frameOrigins: _prevGlobalEntry?.frameOrigins || new Set(),
          };
          globalStore.discoveryDocs.set(svcName, entry);
        }
        scheduleSave();
        sendResponse({ ok: true, service: svcName });
      } catch (err) {
        sendResponse({ error: "Import failed: " + err.message });
      }
      return;
    }
  }
}

// ─── Export Request Builder ──────────────────────────────────────────────────

/**
 * Build a fully-encoded request (URL, headers, body) for export.
 * Reuses the same encoding logic as executeSendRequest but returns the
 * request instead of sending it.
 */
// ─── Exploit probe (interactive per-finding verification) ─────────────────


// Sessions persist past completion so the popup can reopen after the
// probe finishes and still render the result. Capped via TTL + LRU.
const PROBE_SESSION_TTL_MS = 10 * 60 * 1000;
const PROBE_SESSION_MAX = 50;
