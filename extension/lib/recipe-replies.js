// lib/recipe-replies.js — the `R` entries of a recipe (engine/host/solver/recipe.h), read so a verify
// session's instance is answered from the replies the fired path consumed and from nothing else.
//
// The recipe is the text an engine instance stated, so it is input: a malformed one is refused with the first
// clause that breaks it, never asserted on. Every other kind is walked over field by field and not read; the
// engine is the reader of those (solver/recipe.c's recipe_read).

var RECIPE_MAGIC_TEXT = "apiclient-recipe/1\n";
var RECIPE_R_FIELDS = ["method", "mode", "policy", "referrer", "url", "credentials", "body", "occurrence",
                       "status", "text", "type", "sniffed", "urls", "headers", "digest"];

/* The `R` entries of the recipe whose octets are the lower-case hex `hex`: an array of records named by
   RECIPE_R_FIELDS (strings as the recipe holds them, `occurrence` a number and `status` a number or null for a
   network error), or the reason the text is refused. */
function recipeReplies(hex) {
  if (typeof hex !== "string" || hex.length === 0 || hex.length % 2 !== 0 || !/^[0-9a-f]*$/.test(hex))
    return "the recipe is not lower-case hex of whole octets";
  var oct = new Uint8Array(hex.length / 2), i;
  for (i = 0; i < oct.length; i++) oct[i] = parseInt(hex.substr(2 * i, 2), 16);
  var magic = new TextEncoder().encode(RECIPE_MAGIC_TEXT);
  if (oct.length < magic.length || magic.some(function (b, k) { return oct[k] !== b; }))
    return "the recipe does not begin with its format's magic and version";
  var dec = new TextDecoder("utf-8", { fatal: true }), at = magic.length, out = [];
  while (at < oct.length) {
    var kind = String.fromCharCode(oct[at++]), fields = [];
    while (at < oct.length && oct[at] !== 0x0a) {
      if (oct[at] === 0x40) {          // `@` and one slot class
        if (at + 1 >= oct.length) return "the recipe ends inside a slot";
        fields.push(null);
        at += 2;
        continue;
      }
      var len = 0, digits = 0;
      while (at < oct.length && oct[at] >= 0x30 && oct[at] <= 0x39) { len = len * 10 + (oct[at++] - 0x30); digits++; }
      if (digits === 0 || oct[at] !== 0x3a || (digits > 1 && oct[at - digits] === 0x30) || at + 1 + len > oct.length)
        return "the recipe holds a field that is not a length, a colon and that many octets";
      try { fields.push(dec.decode(oct.subarray(at + 1, at + 1 + len))); }
      catch (_) { return "the recipe holds a field that is not UTF-8"; }   // input: a refusal, never a throw
      at += 1 + len;
    }
    if (at >= oct.length) return "the recipe's last entry has no end";
    at++;
    if (kind !== "R") continue;
    if (fields.length !== RECIPE_R_FIELDS.length || fields.indexOf(null) >= 0)
      return "a reply entry holds " + fields.length + " fields, not the " + RECIPE_R_FIELDS.length + " literals of its kind";
    var r = {};
    RECIPE_R_FIELDS.forEach(function (n, k) { r[n] = fields[k]; });
    if (!/^(0|[1-9][0-9]*)$/.test(r.occurrence)) return "a reply's occurrence is not a decimal";
    r.occurrence = Number(r.occurrence);
    if (r.status !== "" && !/^[1-9][0-9]{2}$/.test(r.status)) return "a reply's status is not a decimal";
    r.status = r.status === "" ? null : Number(r.status);
    if ((r.status === null) !== (r.digest === "") || (r.digest !== "" && !/^[0-9a-f]{64}$/.test(r.digest)))
      return "a reply's body digest and status disagree, or the digest is not SHA-256 hex";
    if (r.status !== null && ["basic", "cors", "opaque"].indexOf(r.type) < 0)
      return "a reply's filtered type is none of basic, cors and opaque";
    out.push(r);
  }
  return out;
}

/* A reply entry's header list, `name: value\r\n` lines, as the [name, value] pairs a reply record carries, or
   null for a list that is not such lines. */
function recipeReplyHeaders(text) {
  if (text === "") return [];
  if (!text.endsWith("\r\n")) return null;
  var pairs = [];
  for (var line of text.slice(0, -2).split("\r\n")) {
    var c = line.indexOf(": ");
    if (c <= 0) return null;
    pairs.push([line.slice(0, c), line.slice(c + 2)]);
  }
  return pairs;
}

if (typeof self !== "undefined") {
  self.recipeReplies = recipeReplies;
  self.recipeReplyHeaders = recipeReplyHeaders;
}
if (typeof module !== "undefined") module.exports = { recipeReplies, recipeReplyHeaders };
