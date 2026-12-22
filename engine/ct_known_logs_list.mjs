/* The followed Chrome's built-in Certificate Transparency log list, from
 * components/certificate_transparency/data/log_list.json at the followed tag (the list format of
 * certificate_transparency.proto, as JSON), fetched by chromium_dir.mjs and pinned by its directory's git tree id.
 * Its output is the Rust table net_stack's ct_known_logs compiles in, as Chrome's
 * tools/make_ct_known_logs_list.py writes log_list-inc.cc from the same file:
 * - every log that is or was qualified (any state but pending and rejected), each `logs` entry an RFC 6962 log
 *   and each `tiled_logs` entry a Static CT API log, its operator's name as its current operator;
 * - the qualified ones in the file's order, then the retired ones sorted by log ID with their retirement time;
 * - each log's previous operators by the time they stopped, and the list's own timestamp.
 *
 *   node engine/ct_known_logs_list.mjs --rust <dir>     writes the table into <dir>
 *   node engine/ct_known_logs_list.mjs --check <dir>    exits 1 when <dir>'s table differs from the generated one
 * The table lives in host/net_stack/src/components/certificate_transparency/data, checked in, since a build
 * reaches no network. */

import { createHash } from "node:crypto";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { chromiumDir, followedChromium } from "./chromium_dir.mjs";

const PATH = "components/certificate_transparency/data";
/* The directory's git tree at the followed tag, 159.0.8154.112 (gitiles' listing of
   components/certificate_transparency). */
const TREE = "6a561a83e427ac644a42acadd28dff862050c7b9";
const OUT = "log_list_inc.rs";
const fail = (msg) => { throw new Error("[ct_known_logs_list] " + msg); };

/* _timestamp_to_timedelta_since_unixepoch: seconds since the Unix epoch of a "%Y-%m-%dT%H:%M:%SZ" time, the
   only form strptime there accepts. */
function seconds(timestamp) {
  const m = /^(\d{4})-(\d{2})-(\d{2})T(\d{2}):(\d{2}):(\d{2})Z$/.exec(timestamp) ?? fail("a timestamp " + timestamp);
  const [y, mo, d, h, mi, s] = m.slice(1).map(Number);
  const ms = Date.UTC(y, mo - 1, d, h, mi, s);
  if (new Date(ms).toISOString() !== timestamp.replace("Z", ".000Z")) fail("a timestamp out of range " + timestamp);
  return ms / 1000;
}

/* The one state a log is in, as _is_log_disqualified and _is_log_once_or_currently_qualified assert. */
function state(log) {
  const states = Object.keys(log.state ?? {});
  if (states.length !== 1) fail(log.description + " is in " + states.length + " states");
  return states[0];
}

/* A Rust string literal of `s`, which, as _escape_c_string requires of NUL, holds no control character. */
function rustStr(s) {
  if (typeof s !== "string" || /[\u0000-\u001f\u007f]/.test(s)) fail("a name " + JSON.stringify(s));
  return JSON.stringify(s);
}

const bytes = (b) => "[" + [...b].map((x) => "0x" + x.toString(16).padStart(2, "0")).join(", ") + "]";
const time = (s) => "Time::from_time_t(" + seconds(s) + ")";

/* generate_cpp_file's logs: the once-or-currently-qualified ones, with their operator and type. */
function knownLogs(list) {
  const logs = [];
  for (const operator of list.operators ?? fail("no operators")) {
    for (const [field, type] of [["logs", "Rfc6962"], ["tiled_logs", "StaticCtApi"]]) {
      for (const log of operator[field] ?? fail(operator.name + " has no " + field)) {
        if (["pending", "rejected"].includes(state(log))) continue;
        if ("log_type" in log) fail(log.description + " states a log_type");
        const key = Buffer.from(log.key, "base64"), id = Buffer.from(log.log_id, "base64");
        /* Chrome keys a log by the SHA-256 of its key and the disqualified list by the stated ID, so the two
           must agree for a retired log to be found retired. */
        if (!createHash("sha256").update(key).digest().equals(id)) fail(log.description + "'s log_id is not its key's SHA-256");
        logs.push({ ...log, key, id, current_operator: operator.name, type });
      }
    }
  }
  return logs;
}

/* _to_loginfo_struct as a CtLogInfo. */
function logInfo(log) {
  const previous = [...(log.previous_operators ?? [])].sort((a, b) => seconds(a.end_time) - seconds(b.end_time));
  return "CtLogInfo { log_key: &" + bytes(log.key) + ", log_name: " + rustStr(log.description) +
    ", log_type: LogType::" + log.type + ", current_operator: " + rustStr(log.current_operator) +
    ", previous_operators: &[" + previous.map((p) => "PreviousOperatorEntry { name: " + rustStr(p.name) +
      ", end_time: " + time(p.end_time) + " }").join(", ") + "] }";
}

/* log_list-inc.cc as Rust. */
export function ctKnownLogsRust(json) {
  const list = JSON.parse(json);
  const logs = knownLogs(list);
  const qualifying = logs.filter((l) => state(l) !== "retired");
  const disqualified = logs.filter((l) => state(l) === "retired").sort((a, b) => Buffer.compare(a.id, b.id));
  let out = "// Generated by engine/ct_known_logs_list.mjs from Chromium " + PATH + "/log_list.json at " +
    followedChromium() + " (tree " + TREE + "), as tools/make_ct_known_logs_list.py writes log_list-inc.cc. Do not edit.\n\n" +
    "use crate::base::time::Time;\nuse crate::components::certificate_transparency::ct_known_logs::{\n" +
    "    CtLogInfo, DisqualifiedCtLogInfo, LogType" +
    (logs.some((l) => l.previous_operators?.length) ? ", PreviousOperatorEntry" : "") + ",\n};\n\n" +
    "/// kLogListTimestamp: when the log list was last updated.\n" +
    "pub const LOG_LIST_TIMESTAMP: Time = " + time(list.log_list_timestamp ?? fail("no log_list_timestamp")) + ";\n\n" +
    "/// kCTLogList: the logs qualified now.\npub static CT_LOG_LIST: &[CtLogInfo] = &[\n";
  for (const log of qualifying) out += "    " + logInfo(log) + ",\n";
  out += "];\n\n/// kDisqualifiedCTLogList: the retired logs, sorted by log ID.\n" +
    "pub static DISQUALIFIED_CT_LOG_LIST: &[DisqualifiedCtLogInfo] = &[\n";
  for (const log of disqualified)
    out += "    DisqualifiedCtLogInfo { log_id: " + bytes(log.id) + ", log_info: " + logInfo(log) +
      ", disqualification_date: " + time(log.state.retired.timestamp) + " },\n";
  return out + "];\n";
}

/* The table, from the fetched directory. */
function generated() {
  const dir = mkdtempSync(join(tmpdir(), "ct-log-list-"));
  try {
    chromiumDir(PATH, TREE, dir);
    return ctKnownLogsRust(readFileSync(join(dir, "log_list.json"), "utf8"));
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const [mode, dir] = process.argv.slice(2);
  if (process.argv.length !== 4 || (mode !== "--rust" && mode !== "--check")) {
    console.error("usage: node engine/ct_known_logs_list.mjs --rust <dir> | --check <dir>");
    process.exit(2);
  }
  const text = generated(), to = join(dir, OUT);
  if (mode === "--rust") {
    mkdirSync(dirname(to), { recursive: true });
    writeFileSync(to, text);
    console.log("[ct_known_logs_list] wrote " + to);
  } else if (!existsSync(to) || readFileSync(to, "utf8") !== text) {
    console.log("[ct_known_logs_list] " + OUT + " differs");
    process.exit(1);
  }
}
