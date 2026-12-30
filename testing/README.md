# Testing

The tools here measure the shipped browser; none of them is product code. `node tools/host_build.mjs` builds its three programs into
`out/`: `apiclient-host`, `apiclient-net-process` and `apiclient-renderer-process`, which runs and solves pages.

## The host on a real seed

```
out/apiclient-host --user-data-dir <profile directory> [--additional-trust-anchors <pem>] --seed https://example.com/
```

`--user-data-dir` is the host's profile; one fresh profile per case, so no case starts from another's product.

`--scripted-window <file>` in place of `--window` runs the session in a window with no screen, whose person is the file:
an act a line, listed in `host/window/src/scripted.rs`. `-` reads the acts from the standard input as they arrive, so a test
makes each one after it saw what the last led to. Once that ends, the windows close. The acts enter where a platform's window hands its own, so they are judged as
a person's. `testing/window_native.mjs` types an address, goes back, reloads, sends a request that the solver found and closes the
window, over two sessions that share a profile, and keeps pictures of the window with `--pictures <dir>`:

```
node testing/window_native.mjs --host out/apiclient-host
```

`testing/window_tests.mjs --host <apiclient-host> [--chrome <binary>]` runs every `testing/window_*_native.mjs` that there is, several at a time, and
counts what passed, what is red and what cannot run where it is, which says why (`notRun` of `testing/host_session.mjs`). `tests.yml` has it on Linux
and Windows before a landing, with Chrome, and `packages.yml` on macOS once a night, without.

`--window-size=<width>,<height>` gives that window its size, the toolbar in it, before the first page loads; a `resize` comes behind that. The
solver panel is shut where `--disable-solver` leaves it nothing to show, and else as the profile has it. `testing/window_size_native.mjs` starts
the host many times, with the panel open and shut, and has a page say in its first script how wide it is, which has to be so ever after.

`testing/window_omnibox_native.mjs` does what the address bar is for: addresses, words that are looked for, what it proposes from the history, and
the text in it by keys and the pointer. It goes on to the list of the history (Ctrl+H) and, in the sessions after that on the profile, to the tabs and
the windows of the one before (Ctrl+Shift+T, which `--restore-last-session` does as the window opens).

`testing/window_acts_native.mjs` has a row for each act of docs/spec/host.md "What a person does in the window", on a page of its own each. A
row that does not hold yet says with `lacks` what is missing, and fails once it holds, so who builds it takes the word away.

`testing/window_sends_native.mjs` finds a request of the solver panel by the filter, opens it, writes a value into its Send form, takes the send
back once and confirms it once, and compares what the server was asked with that.

`testing/window_composes_native.mjs` changes a value of a request that the page signs. Its server refuses what was changed by hand, and takes what
the page's own code made again by "Compose".
`testing/window_renews_native.mjs` does the same with a token that the server takes once, out of the head and the body of its reply to another request.

`testing/window_tabs_native.mjs` does the same with several pages in one window: it opens, switches, moves and closes them, and looks which one
stands before the person, what the server was asked and what each page knows of whether it is seen.

`testing/window_solvers_native.mjs` opens more pages that are solved than the machine has cores, and looks whether the last tab and the first take a key.

`testing/window_caches_native.mjs` has two tabs of a site keep replies in the same caches, and looks what each finds of the other.

`testing/window_silent_native.mjs` clicks in pages that compute for seconds or without end, and looks when the person is asked whether they wait, and
what becomes of the page that they exit.

`testing/window_address_native.mjs` has a page try to stand under another one's address, and compares the address bar as it is drawn.

`testing/window_popups_native.mjs` has a page open popups, move, size, raise and close them, and does with each window what a person does, so that
one goes on when another is closed and the session ends with the last. `testing/window_browsers_native.mjs` opens windows as the person does, takes a tab
off its strip and into that of another window, and looks that its page goes on as it stood. It begins with no address, as the desktop's menu starts it.
`testing/window_frame_native.mjs` has a window that the system draws no frame for, whose buttons and strip the person uses.
`testing/window_marker_native.mjs` gives an origin a marker, and looks for it before its address, on its tab and in its popup, and before no other address.
`testing/window_form_native.mjs` sends forms of an `https:` page by plain HTTP, and sees that the person is asked first.
`testing/window_isolated_native.mjs` isolates a site and has others open it, frame it, ask it and hold its window in each way there is, and the site lead out and be
come back to; each row has the same act without the isolation beside it, where it does reach the site.
`testing/window_cookies_native.mjs` has two tabs of one site read what the other set, ends the process that has the cookies, and starts the browser again. Then the person takes away what the site keeps, and
the next request, the open page and the next start find nothing.
`testing/window_drags_native.mjs` drags elements, links and texts in a page and its frame, and files, texts and links from outside, beside Chrome's window, and compares what each document hears.
`testing/window_full_screen_native.mjs` has elements of a page, and of one in its frames, take the whole screen, and looks at who gets it, what the browser
says over it and what ends it, and that each document hears of it with its size by that, however late the window or the page around it has its own.

`testing/window_clipboard_native.mjs` copies and pastes beside the system's own programs, under X11 on Linux. `cargo test -p apiclient-window --test wayland`
has another program beside a window in a session of Wayland, whose compositor, a `sway` without a screen, it starts itself. `--test x11_frame`
has a window manager beside one on an X server of its own, for the shadow, the edges and what the manager is asked for.

`testing/window_dialogs_native.mjs` answers what pages ask with `alert()`, `confirm()` and `prompt()`, and leaves a page that asks without end by
another tab, by closing its own, by a reload and by an address, each without an answer. It leaves a page that wants the person to be asked before
that in each of these ways, and closes the window over it. `testing/window_permission_native.mjs` answers the question whether a site may read the
clipboard in each way that there is, starts the browser again, and takes the answer back by the button at the address.
`testing/window_network_native.mjs` has a page of the web, which comes by way of a proxy, ask a server of this machine for something, answers that
question, and looks at when the server hears of it.

`testing/window_downloads_native.mjs` follows links to files, of a server, of `data:` and of `blob:`, and compares what is in the directory for
downloads, and the names of it, with what Chrome 159 has there.

`testing/window_files_native.mjs` chooses files for the controls of a page, by a path, by the keys and several at once, and compares what the page
hears and reads with what Chrome 159 gives it for the same files.

`testing/window_sign_in_native.mjs` gives a server that asks for credentials wrong ones, the right ones and none, and compares what it heard.

`testing/window_leaves_native.mjs` goes from page to page and closes the window, and compares what the pages send, keep and store as they are left
with what Chrome has of them.

`testing/page_acts_native.mjs` clicks, points and turns the wheel in a page, and compares what its listeners ask the server for and what the
window shows with what Chrome does.

`testing/page_alone_native.mjs` kills the process of the page and that of its solver in turn, and looks whether the other
goes on.

`testing/saved_pages_native.mjs` serves pages kept on disk and says of each what the solver found, what it came to that is not
built, and whether its renderer lived. `testing/orb_native.mjs` has a script, an image and a style sheet each load files of another
origin, of many types and contents, and compares which of them load with Chrome. `testing/integrity_native.mjs` loads scripts, styles and modules that state an `integrity`
and compares each answer with Chrome's. `testing/style_requests_native.mjs` compares what a page's style sheets have it ask for, the
sheets that they import, faces and images, with what Chrome does. `testing/solving_sends_native.mjs` looks at what a server is asked beside
what the page does on a visit, and at what comes of the answers, `testing/frame_solver_native.mjs` has a frame of another site solved under its own origin, `testing/talk_native.mjs` a page and a frame of another site whose paths ask and answer each other, `testing/window_paths_native.mjs` the windows and the frames that only a path makes, and `testing/navigation_native.mjs` the headers of each navigation, a page's own and the person's, with those that
Chrome sent for the same acts, and what a page finds of the cookies, the storage and the history state that another left.

These read what a server is asked by a session without a window, each run as
`node testing/<name>.mjs --host <apiclient-host>`, all but the first two with `--chrome <binary>` too.
`cors_preflight_native` counts the preflights of a page's cross-origin requests, and `observed_repeat_native` the sends of a
request the page makes twice; given `--chrome` alone, each reads the same page in Chrome.
`cookie_h2_native` compares the HTTP/2 frames of a page's cookies with Chrome's, and `wire_h1_native` the HTTP/1.1 bytes of a page's
requests. `connections_native` compares over how many connections they go, and `wire_timing_native` what the page is told of
when each part of its loads was done and how large they were. `wire_websocket_native` compares a page's WebSockets over either,
`wire_events_native` its event streams, its cache modes and the requests that it gives up, `wire_pieces_native` what it sees of itself and of
replies as they come, `wire_reports_native` what its documents report of themselves and when, `wire_scripts_native` what its modules and its workers ask for and see, `wire_frames_native` what documents of
other origins in its frames find and ask for, `wire_frame_goes_native` where such documents go and have others go, `wire_clusters_native` how
those of one origin reach each other, `wire_images_native` which of them has an image that both ask for, `wire_ports_native` what comes to the MessagePorts that they send each other, `frame_acts_native`
where the focus and the keys go among them, and of those of the window, which `testing/window_tests.mjs` runs, `window_openers_native` what a page and the windows that it opens find of each other, by clicks in a
window without a screen, `window_history_native` where Back and Forward lead in a page with frames and what each document finds of the one history,
`videos_native` the pictures of videos in the window, by their sizes, their times and where their bytes come from, and on canvases, `sounds_native` what a page lets be heard and the sign for it on the tab, by a sound server of its own (`testing/sound_server.mjs`, on Linux), `frame_pictures_native` the pixels of the window that shows them and what each hears of
the pointer, `pickers_native` the lists that selects drop down, `window_keys_native` what the browser's own keys do and what a page hears of
them, `window_typing_native` what they type and paste into fields, `window_composing_native` a letter of two keys and what an input method has under
way, `window_lines_native` the browser's own lines with texts that a renderer draws for it, and `window_zoom_native` what a page has of the zoom that the person gives it.
In Chrome's window they press and type as a person's hand does, by `testing/x11_pointer.mjs` and `testing/windows_pointer.mjs`.
`wire_partitioned_native` compares which cookies a page has under which others.
`wire_mixed_native` compares what an `https:` page and its frames ask plain HTTP for.
`wire_opaque_native` compares what elements have of blocked answers of another origin, straight, by a service worker and by its cache.
`wire_strict_native` compares which hosts are never asked by plain HTTP.
`wire_clear_site_data_native` compares what a server has the browser take away of its site.
`wire_databases_native` compares what a page has kept in its databases, which a worker of its site has open too, and once the browser was started again.
`wire_locks_native` compares which page, worker or frame of a site has a lock, and which waits for one.
`wire_caches_native` compares what a page has kept in its caches, in frames and once the browser was started again, and `wire_shared_workers_native` the
workers that several documents have together, with a solver beside them that asks the server nothing. `wire_service_workers_native` compares what a page hears of
its service workers, what these answer, post and ask for, `wire_routes_native` what their static routes have answered by whom, `wire_workers_kept_native` what the profile has of them once the browser was killed or closed in
the middle of their work, and `wire_worker_policies_native` what each kind of worker may ask for by its own embedder policy.
`wire_push_native` compares what a page and its service worker read of push and notifications, and has the solver find what they ask for behind each.
`testing/ci/wire_beside_chrome.sh` runs all of these but those of the window, as `programs.yml` does for each landing on main, and for a lane's revision by
`node tools/ghtest.mjs <rev> --lane <name> --chrome`.

## The host against who it cannot trust

A page, its renderer and its servers can end a renderer and nothing else. Three tests hold the whole host to that, each with programs of its own in
the renderer's place (`testing/native/hosts.rs`): `lying_renderer` tells the lies that are written down in it, `changed_words` changes what our own
renderer says by a seed, and `every_answer` crosses the requests of a page with the answers of a server. The last two take `--seed`, and
`changed_words` `--seconds` and, for one run, the `--changes` that it stated:

```
cargo build --workspace --bins
cargo test -p apiclient-host --test every_answer -- --seed 2
cargo test -p apiclient-renderer-process --test changed_words -- --seed 1000 --seconds 60
```

`.github/workflows/hostile.yml` runs other seeds each night. What they find is mended and written down in `lying_renderer`.

## Real sites

`testing/sites.mjs` opens each site of `testing/sites.json`, or those it is given, once for a minute, and writes a table: the endpoints that
the page's own code asked, those that only other paths of it compose, the attacks proven, the processes that ended before their time,
what scripts threw and what is not built. With `--chrome` it says too which requests Chrome makes and we do not, and the other way round.

```
node tools/host_build.mjs                 # or node tools/getbuild.mjs <sha> <dir>, which fetches what GitHub built
node testing/sites.mjs out <results> --chrome /opt/chrome-for-testing-<version>/chrome linear=https://linear.app/
```

`testing/usecounters.mjs` ranks what is not built by Chrome's use counters.

## What the main thread of a page costs

`testing/heard.mjs` keeps all that the renderer of a visit hears in the host's window until the page rests: each message, and each look at the clock.
`heard_renderer --again <file>` runs that visit by itself, with no host, no sandbox and nothing by chance, so valgrind counts its instructions, and two builds
are compared by one number that no load of the machine moves. The file has the pages of who serves them, so it stays out of the repository.

```
cargo build --release -p apiclient-renderer-process --example heard_renderer
node testing/heard.mjs out target/release/examples/heard_renderer <file> https://example.com/
valgrind --tool=callgrind target/release/examples/heard_renderer --again <file>
```

## Published apps, against what their servers state

`testing/apps.mjs` measures how much of an app's API the solver learns logged out: it fetches published apps whose archive holds the built front
end and the server's endpoints, serves the files and refuses everything else with 401, and says after 20, 60 and 200 million units of work how
many of the endpoints it named, of how many of them one request is whole with values that the page names (usable), of how many it is whole but
for what a person types, how many requests are whole without a value that the tool made up, and which requests no endpoint takes. The fields
of queries and bodies are counted too, and those of them of which the page names a value: it sends it, compares the field with it, or has it in
a control's list. It says also how many of the scripts that came ran, and how many of their functions some path called, since
what stands behind a screen that no path draws is in none of the other numbers. A reply comes behind some work and not in the order of the
requests, as in the product; `--seed` draws another order. The archives, by their addresses and
hashes, stand in the file, and stay in the directory that `--dir` names.

```
cargo build --release -p renderer-solver --example explore
node testing/apps.mjs --explore <target directory>/release/examples/explore --dir <directory> [--list] [open-webui]
```

`.github/workflows/apps.yml` does so each day for one of them in turn, for 500 million units and once more with the worlds of all paths let go
every 27 million, and puts the table on the `ci-results` branch. It is red where the program ended early.

`testing/apps_window.mjs` opens the same apps in the window as a person does, clicks, types and scrolls, and fails where a process ended or
nothing is shown. Each build of `programs.yml` runs it, so it reads every landing on real pages:

```
node testing/apps_window.mjs <programs> <directory> [--pictures <directory>] [open-webui]
```

`testing/moving_window.mjs` has two pictures of pages that move by themselves alone, by animations and transitions, and of a list that the person
scrolls while the page's script runs, which have to differ, and of pages that show nothing of that, which have to take no time of the
processor. `programs.yml` runs it as well:

```
node testing/moving_window.mjs <programs> [spinner]
```

## Proofs in real Chrome

`testing/poc_chrome.mjs` opens the attacks a result calls proven in real Chrome, from an attacker's page and with
real input, and says of each whether it fired, did not, or cannot be performed from what its record states.
`testing/firing_range/measure.mjs` runs the host over the client-side pages of Google's Firing Range and then that
check, as one measure. `seeds.json` states for each page whether an attacker's page can run script in it and why not, so
the measure counts the attackable pages proven and missed and the claims on pages that are not attackable, which must be
none. Its `--report` compares two runs:

```
node testing/firing_range/measure.mjs <artifacts-dir> <out-dir> --chrome /opt/chrome-for-testing-<version>/chrome
node testing/firing_range/measure.mjs --report <out-dir> <out-dir before>
node testing/poc_chrome.mjs <chrome> <out.json> <result file or directory>...
```

`testing/findings/` holds small pages with attacks on them, each attack with its steps and the verdict a solver must give
it (`rows.json`). `node testing/findings/check.mjs <chrome>` performs them all in real Chrome against a local server.

`testing/published_holes.mjs` names published apps and widgets with a client-side hole that is known and mended, each at the version with it and at one
without. `testing/findings/published.mjs` performs the advisory's own proof on both in real Chrome, and then says whether the solver finds the
hole, by how much work, and whether it claims one where none is. Rows that are held back are run and counted, and nobody mends anything for them:

```
node testing/findings/published.mjs --dir <directory of the archives> --chrome <binary> --host <apiclient-host> [--rows <name>,<name>] [--units 100]
```

`.github/workflows/published-holes.yml` does so once a week. What a finding is stands in `<name>-<version>.said.json` of the directory alone and is
never printed: one at a version without the hole may be a hole that nobody was told of. Such a row is run by hand, and what comes of it goes to the
person and into no file of the repository.

## Rules that are not style

* **One targeted minimal test at a time.** Never a bulk sweep against live sites.
* **Clear storage before concluding any bug.**
* **One run of a live site is not a measurement.** The bytes, the server's answers and the
  order orphans are reached all move under you. Report a live number with its run count, its
  spread, the ENGINE's revision and the HOUR, or do not report it as a comparison — the
  subject's own revision is not ours to state.
  This repository keeps no copy of anybody else's site. Compare what does not move with reach:
  a crash's identity, an identity read within one sample, a count that cannot be true, a value
  that is wrong rather than small.
* **On a site that aborts, the endpoint count beside the crash is noise.** How much a run
  learned before it died is a function of where the crash landed. The crash record is the
  stable fact.
* The corpora (test262, WPT) belong to the main agent and run once a day on GitHub's machines.

## The web platform tests

`.github/workflows/wpt.yml` runs all of them once a night in the release programs, on five machines, where the browser changed. The table
beside Chrome's own results is `ci/<revision>/wpt.md` on the `ci-results` branch, and on the results page by area
(`testing/wpt/areas.json`). For a change, run what it touches, by an area or by paths, on one machine:

```
gh api -X POST 'repos/{owner}/{repo}/actions/workflows/wpt.yml/dispatches' -f ref=main -f 'inputs[ref]=<revision>' -f 'inputs[what]=/css/css-multicol/'
```

Here, with a WPT checkout, its `python3 wpt manifest --path <manifest>` and Chrome's results:

```
node testing/wpt/chrome_run.mjs <chrome.json>
node testing/wpt/run.mjs <programs> <wpt checkout> <manifest> <out.jsonl> /dom/nodes/ /css/css-grid/
node testing/wpt/table.mjs <chrome.json> <chrome version> <wpt revision> <out.jsonl>
```

Pages that are compared as pictures are among them; `--pictures <dir>` keeps the two pictures of each that fails.
