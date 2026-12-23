/* The native engine program as an engine process of the native host (host/engine/src/protocol.rs):
 * each zone call read from the channel at descriptor 3 is answered by the main.c entry it names, one call at a
 * time, and the instance's disk tier is the zone's, asked for through the protocol's storage requests.
 *
 * It is a development vehicle (`apiclient-host --engine-native`): the zone starts this program unsandboxed, so a
 * debugger can attach. Its stdio streams are written as the protocol's Output events, as the WASM engine
 * process's fd_write is, and both are flushed before each answer, so every byte a call wrote precedes the answer.
 * check.h's records go to descriptor 2 with write(2), past stdio, and reach the zone's stderr without this
 * channel. The shipped engine process is host/engine's, around the WASM build. The zone's frames are this codebase's computation, so a frame
 * that does not decode is a CHECK. */
#if !defined(__EMSCRIPTEN__)
#include <errno.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <sys/uio.h>
#include <unistd.h>

#include "check.h"
#include "core/fonts/font_platform.h"
#include "engine_process.h"
#include "qjs_abi.h"
#include "solver/engine.h"

/* Where the zone places the channel (host/sandbox's CHANNEL_FD). */
#define CHANNEL_FD 3
#define ACEP_VERSION 27
/* A payload's leading fields: the magic, the version and the kind byte. */
#define ACEP_HEAD 7
/* A frame's length prefix and its payload's leading fields. */
#define FRAME_HEAD (8 + ACEP_HEAD)
/* qjs_init's operands after the document (protocol.rs's INIT_FACTS) and a request's identity (IDENTITY). */
#define INIT_FACTS 20
#define IDENTITY 8
/* The most parts one disk tier write carries: engine.c writes a stub's graph, head, track and held arrays. */
#define SPILL_PARTS_MAX 64

/* protocol.rs's kinds, which that file states. */
enum {
    K_MODULE = 1, K_INIT, K_LOAD, K_SET_REFERENCED, K_SET_ARRIVAL, K_BEGIN, K_STEP, K_PENDING, K_HOST_REQUESTS,
    K_HOST_NOTICES, K_RESULT, K_RESULT_NEXT, K_TEARDOWN, K_SET_ATTACKER_SITE, K_SET_BINARY_DIGEST,
    K_RECEIVE_COOKIES, K_REQUEST, K_PROVIDE, K_DECLINE, K_SURFACE, K_SPILL_WRITTEN, K_SPILL_BYTES,
    K_HOST_REPLY, K_HOST_DECLINE, K_HOST_ANSWER, K_REQUEST_PARK, K_PARK_NEXT, K_ROUTE, K_WORLD_GONE,
    K_PERFORM, K_HOST_ANSWER_REMOTE, K_HOST_ANSWERS_EXHAUSTED, K_JOIN, K_PAINT, K_REQUEST_PAINT_EVERY_WORLD,
    K_SET_OBSERVED_WORLD, K_SET_PRESENTED,
    K_NOVELTY_LEARN = 40, K_NOVELTY_TAKE, K_RECORD_TAKE, K_LEVEL1_ACCOUNT,
    K_SET_POPUPS_ALLOWED = 44, K_ADOPT_ENVIRONMENT, K_PERSON_POINTER, K_APPLY_VIEW_STATE, K_PERSON_HIT_INTENT,
    K_PARK_BLOB, K_PARK_BLOB_PUT, K_PERSON_TRAVERSE, K_PERSON_RESIZE, K_PAINT_DOCUMENT, K_PERSON_KEY,
    K_PERSON_LEAVE, K_SET_REPLAYS_PERSON, K_PERSON_ACT, K_PERSON_ENDED, K_PERSON_NAVIGATE, K_PERSON_DISPLAY,
    K_PERSON_QUIT, K_PACE_CLOCK, K_PACED_WAIT, K_PACED_REACHED, K_PERSON_WHEEL, K_PAINT_SERIAL,
    K_PERSON_FRAGMENT, K_WATCH_PROOF,
    K_PERSON_MOVE_WAITING, K_PARK_ROOM, K_PERSON_COMMAND, K_SEAT_HISTORY_ENTRY, K_SET_SEEN, K_PAINT_AHEAD,
    K_SET_READERS,
    K_FONT_ANSWER, K_FONT_FILE,
    K_READY = 0x81, K_ANSWER_I32, K_ANSWER_BYTES, K_ANSWER_UNIT, K_OUTPUT, K_SPILL_WRITE, K_SPILL_READ,
    K_SPILL_DROP, K_PICTURE, K_FONT_ASK, K_FONT_READ,
};

static void put_u64(uint8_t *p, uint64_t v)
{
    for (int i = 0; i < 8; i++) p[i] = (uint8_t)(v >> (8 * i));
}

static uint64_t get_u64(const uint8_t *p)
{
    uint64_t v = 0;

    for (int i = 0; i < 8; i++) v |= (uint64_t)p[i] << (8 * i);
    return v;
}

static void put_head(uint8_t h[FRAME_HEAD], uint64_t payload, uint8_t kind)
{
    put_u64(h, payload);
    memcpy(h + 8, "ACEP", 4);
    h[12] = ACEP_VERSION & 0xff;
    h[13] = ACEP_VERSION >> 8;
    h[14] = kind;
}

/* Reads exactly `n` bytes, answering 0 where the stream ends before the first of them, which only a frame
   boundary (`boundary`) may meet. */
static int read_exact(uint8_t *b, size_t n, int boundary)
{
    size_t got = 0;

    while (got < n) {
        ssize_t r = read(CHANNEL_FD, b + got, n - got);

        if (r < 0 && errno == EINTR) continue;
        CHECKF(r >= 0, "the zone's channel is unreadable (errno %d)", errno);
        if (r == 0) {
            CHECK(boundary && got == 0, "the zone's channel ended inside a frame");
            return 0;
        }
        got += (size_t)r;
    }
    return 1;
}

/* Writes `n` iovecs whole. A failed write means the zone is gone, and the process ends, as host/engine's does. */
static void write_all(struct iovec *v, int n)
{
    while (n > 0) {
        struct msghdr m = { .msg_iov = v, .msg_iovlen = (size_t)n };
        ssize_t w = sendmsg(CHANNEL_FD, &m, MSG_NOSIGNAL);

        if (w < 0 && errno == EINTR) continue;
        if (w <= 0) _exit(1);
        while (n > 0 && (size_t)w >= v->iov_len) {
            w -= (ssize_t)v->iov_len;
            v++;
            n--;
        }
        if (n > 0) {
            v->iov_base = (uint8_t *)v->iov_base + w;
            v->iov_len -= (size_t)w;
        }
    }
}

/* One write of stdio stream `cookie` (1 or 2) as an Output event: host/engine/src/imports.rs's fd_write for the
   WASM instance, whose output the zone relays and reads (host/engine/src/process.rs). */
static ssize_t output_write(void *cookie, const char *b, size_t n)
{
    uint8_t h[FRAME_HEAD + 9];
    struct iovec v[2];

    put_head(h, ACEP_HEAD + 9 + n, K_OUTPUT);
    h[FRAME_HEAD] = (uint8_t)(uintptr_t)cookie;
    put_u64(h + FRAME_HEAD + 1, n);
    v[0] = (struct iovec){ h, sizeof h };
    v[1] = (struct iovec){ (void *)b, n };
    write_all(v, 2);
    return (ssize_t)n;
}

/* stdout and stderr replaced by line-buffered streams whose writes are Output events. */
static void output_install(void)
{
    FILE *out = fopencookie((void *)(uintptr_t)1, "w", (cookie_io_functions_t){ .write = output_write });
    FILE *err = fopencookie((void *)(uintptr_t)2, "w", (cookie_io_functions_t){ .write = output_write });

    CHECK(out != NULL && err != NULL, "the engine process could not open its Output streams");
    CHECK(fflush(stdout) == 0 && fflush(stderr) == 0, "the engine process could not flush its streams");
    CHECK(setvbuf(out, NULL, _IOLBF, BUFSIZ) == 0 && setvbuf(err, NULL, _IOLBF, BUFSIZ) == 0,
          "the engine process could not line-buffer its Output streams");
    stdout = out;
    stderr = err;
}

/* The frame head of a storage answer of `kind`, read into `h`, answering its payload's length. */
static uint64_t storage_head(uint8_t h[FRAME_HEAD], uint8_t kind)
{
    read_exact(h, FRAME_HEAD, 0);
    CHECK(!memcmp(h + 8, "ACEP", 4) && h[12] == (ACEP_VERSION & 0xff) && h[13] == ACEP_VERSION >> 8,
          "the zone answered a storage request with a frame of another protocol or version");
    CHECKF(h[14] == kind, "the zone answered a storage request with a call of kind %#x, not %#x", h[14], kind);
    return get_u64(h);
}

/* The disk tier (solver/engine.h's EngineSpillStore) the zone keeps for this instance, as host/engine's
   SpillStore keeps the WASM instance's. A write and a read run at the allocator's floor, so they allocate
   nothing: the parts are sent from where they lie and a read's bytes land in the caller's buffers. */
static int acep_spill_write(const EngineSpillPart *parts, int n, uint64_t *key)
{
    uint8_t h[FRAME_HEAD + 8], a[FRAME_HEAD + 8];
    struct iovec v[1 + SPILL_PARTS_MAX];
    uint64_t total = 0, k;

    CHECKF(n >= 0 && n <= SPILL_PARTS_MAX, "a disk tier write of %d parts, past the %d one frame carries",
           n, SPILL_PARTS_MAX);
    for (int i = 0; i < n; i++) {
        total += parts[i].n;
        v[1 + i] = (struct iovec){ (void *)parts[i].b, parts[i].n };
    }
    put_head(h, ACEP_HEAD + 8 + total, K_SPILL_WRITE);
    put_u64(h + FRAME_HEAD, total);
    v[0] = (struct iovec){ h, sizeof h };
    write_all(v, 1 + n);
    CHECK(storage_head(a, K_SPILL_WRITTEN) == ACEP_HEAD + 8, "the zone's SpillWritten carries other than a key");
    read_exact(a + FRAME_HEAD, 8, 0);
    k = get_u64(a + FRAME_HEAD);
    if (k == 0) return -1;
    *key = k;
    return 0;
}

static int acep_spill_read(uint64_t key, size_t off, uint8_t *const *bufs, const size_t *lens, int n)
{
    uint8_t q[FRAME_HEAD + 24], h[FRAME_HEAD], flag, l[8];
    uint64_t total = 0, len;
    struct iovec v;

    for (int i = 0; i < n; i++) total += lens[i];
    put_head(q, ACEP_HEAD + 24, K_SPILL_READ);
    put_u64(q + FRAME_HEAD, key);
    put_u64(q + FRAME_HEAD + 8, off);
    put_u64(q + FRAME_HEAD + 16, total);
    v = (struct iovec){ q, sizeof q };
    write_all(&v, 1);
    len = storage_head(h, K_SPILL_BYTES);
    read_exact(&flag, 1, 0);
    if (flag == 0) {
        CHECK(len == ACEP_HEAD + 1, "the zone refused a disk tier read and sent bytes beside the refusal");
        return -1;
    }
    CHECKF(flag == 1 && len == ACEP_HEAD + 1 + 8 + total, "the zone answered a %llu-byte disk tier read with a "
           "%llu-byte payload flagged %u", (unsigned long long)total, (unsigned long long)len, flag);
    read_exact(l, 8, 0);
    CHECK(get_u64(l) == total, "the zone's disk tier bytes are not the length the read asked for");
    for (int i = 0; i < n; i++) read_exact(bufs[i], lens[i], 0);
    return 0;
}

static void acep_spill_drop(uint64_t key, size_t len)
{
    uint8_t q[FRAME_HEAD + 16];
    struct iovec v = { q, sizeof q };

    put_head(q, ACEP_HEAD + 16, K_SPILL_DROP);
    put_u64(q + FRAME_HEAD, key);
    put_u64(q + FRAME_HEAD + 8, len);
    write_all(&v, 1);
}

static const EngineSpillStore ACEP_SPILL = { acep_spill_write, acep_spill_read, acep_spill_drop };

/* The machine's fonts (core/fonts/font_platform.h), the zone's as the disk tier is: `n` bytes sent as a request of `kind`, and the
   `len` bytes of its answer, of `answer`, read into `to`. */
static void font_request(uint8_t kind, const uint8_t *b, size_t n, uint8_t answer, uint8_t *to, size_t len)
{
    uint8_t h[FRAME_HEAD + 8], a[FRAME_HEAD], l[8];
    struct iovec v[2] = { { h, sizeof h }, { (void *)b, n } };

    put_head(h, ACEP_HEAD + 8 + n, kind);
    put_u64(h + FRAME_HEAD, n);
    write_all(v, 2);
    CHECK(storage_head(a, answer) == ACEP_HEAD + 8 + len, "the zone answered for the machine's fonts at another length");
    read_exact(l, 8, 0);
    CHECK(get_u64(l) == len, "the zone's answer for the machine's fonts is not the length its frame is");
    read_exact(to, len, 0);
}

static void acep_font_ask(const uint8_t *question, size_t n, uint8_t reply[FONT_REPLY_BYTES])
{
    font_request(K_FONT_ASK, question, n, K_FONT_ANSWER, reply, FONT_REPLY_BYTES);
}

static void acep_font_read(const uint8_t key[FONT_KEY_BYTES], uint8_t *to, size_t len)
{
    font_request(K_FONT_READ, key, FONT_KEY_BYTES, K_FONT_FILE, to, len);
}

static const FontPlatformStore ACEP_FONTS = { acep_font_ask, acep_font_read };

/* One answer: the kind's fixed fields, then `bn` bytes, after every byte this process wrote to its streams. */
static void answer(uint8_t kind, const uint8_t *fields, size_t fn, const char *bytes, size_t bn)
{
    uint8_t h[FRAME_HEAD];
    struct iovec v[3];

    CHECK(fflush(stdout) == 0 && fflush(stderr) == 0, "the engine process could not flush its streams");
    put_head(h, ACEP_HEAD + fn + bn, kind);
    v[0] = (struct iovec){ h, sizeof h };
    v[1] = (struct iovec){ (void *)fields, fn };
    v[2] = (struct iovec){ (void *)bytes, bn };
    write_all(v, 3);
}

static void answer_unit(void) { answer(K_ANSWER_UNIT, NULL, 0, NULL, 0); }

static void answer_i32(int r)
{
    uint8_t f[4];
    uint32_t u = (uint32_t)r;

    for (int i = 0; i < 4; i++) f[i] = (uint8_t)(u >> (8 * i));
    answer(K_ANSWER_I32, f, sizeof f, NULL, 0);
}

/* An entry's string, copied out before the next call, which may reuse it. */
static void answer_string(const char *s, const char *entry)
{
    uint8_t f[8];
    size_t n;

    CHECKF(s != NULL, "%s answered no string", entry);
    n = strlen(s);
    put_u64(f, n);
    answer(K_ANSWER_BYTES, f, sizeof f, s, n);
}

/* The layers `qjs_paint_layers` states above the image's first picture, as protocol.rs's `Picture.layers`: their
   count, then each one's kind byte (0 picture, 1 surface, 2 group, 3 end) and fields, every picture `n` bytes.
   Answers the encoding's length and writes it when `send`, so the frame's length is known before its head. */
static uint64_t picture_layers(const char *text, uint64_t n, int send)
{
    const char *p = text, *eol;
    uint64_t total = 8, count = 0;
    unsigned k = 0;
    uint8_t f[9];
    struct iovec v[2];

    for (const char *e = text; *e != '\0'; e++) count += *e == '\n';
    CHECKF(count == 0 || !strncmp(text, "picture\n", 8), "qjs_paint_layers does not open with the first "
           "picture: `%s`", text);
    if (count > 0) {
        count--;
        p += 8;
    }
    if (send) {
        put_u64(f, count);
        v[0] = (struct iovec){ f, 8 };
        write_all(v, 1);
    }
    for (; *p != '\0'; p = eol + 1) {
        uint8_t num[14 * 8];
        size_t name_n = 0, num_n = 0;
        const char *name = NULL;
        char *end;

        eol = strchr(p, '\n');
        CHECKF(eol != NULL, "qjs_paint_layers ends with an unterminated line: `%s`", p);
        if (!strncmp(p, "picture\n", 8)) {
            const uint8_t *px = qjs_paint_picture(++k);

            f[0] = 0;
            put_u64(f + 1, n);
            total += 9 + n;
            if (send) {
                v[0] = (struct iovec){ f, 9 };
                v[1] = (struct iovec){ (void *)px, n };
                write_all(v, 2);
            }
            continue;
        }
        if (!strncmp(p, "end\n", 4)) {
            f[0] = 3;
        } else if (!strncmp(p, "group ", 6)) {
            double o = strtod(p + 6, &end);
            uint64_t bits;

            CHECKF(end == eol, "qjs_paint_layers wrote a group line outside main.c's grammar: `%.*s`",
                   (int)(eol - p), p);
            memcpy(&bits, &o, 8);
            f[0] = 2;
            put_u64(num, bits);
            num_n = 8;
        } else {
            const char *q;

            CHECKF(!strncmp(p, "surface ", 8), "qjs_paint_layers wrote a line outside main.c's grammar: `%.*s`",
                   (int)(eol - p), p);
            name = p + 8;
            q = strchr(name, ' ');
            CHECKF(q != NULL && q < eol && q > name, "qjs_paint_layers wrote a surface line with no document: "
                   "`%.*s`", (int)(eol - p), p);
            name_n = (size_t)(q - name);
            /* The origin's two integers, then the clip's four and the radii's eight doubles. */
            for (int i = 0; i < 14; i++) {
                uint64_t bits;

                if (i < 2) {
                    long long o = strtoll(q, &end, 10);

                    CHECKF(end != q && o >= INT32_MIN && o <= INT32_MAX, "qjs_paint_layers wrote a surface "
                           "origin outside an i32: `%.*s`", (int)(eol - p), p);
                    bits = (uint64_t)(int64_t)o;
                } else {
                    double d = strtod(q, &end);

                    CHECKF(end != q, "qjs_paint_layers ended a surface line early: `%.*s`", (int)(eol - p), p);
                    memcpy(&bits, &d, 8);
                }
                put_u64(num + num_n, bits);
                num_n += 8;
                q = end;
            }
            CHECKF(q == eol, "qjs_paint_layers wrote a surface line past its fields: `%.*s`", (int)(eol - p), p);
            f[0] = 1;
            put_u64(f + 1, name_n);
        }
        /* A surface's kind and name length, then its name; a group's or an end's kind; then the numbers. */
        total += (name != NULL ? 9 + name_n : 1) + num_n;
        if (send) {
            struct iovec w[3] = { { f, name != NULL ? 9 : 1 }, { (void *)name, name_n }, { num, num_n } };

            write_all(w, 3);
        }
    }
    return total;
}

/* The image `px` that `qjs_paint` or `qjs_paint_document` answered, with its registers, as protocol.rs's
   `Picture`: the world, the title, its grade, the framed, complete and loaded flags, the canvas colour, the two
   sides, the first picture's run and the layers above it. The shape rules `Picture::check` refuses by are asserted here before
   the send, so a picture the zone would refuse is this engine's defect at its origin. */
static void answer_picture(const uint8_t *px)
{
    unsigned n = qjs_paint_bytes(), w = qjs_paint_width(), h = qjs_paint_height();
    int framed = qjs_paint_framed(), complete = qjs_paint_complete(), loaded = qjs_paint_loaded();
    const char *world = qjs_paint_world(), *forced = qjs_paint_forced(), *title = qjs_paint_title();
    const char *layers = qjs_paint_layers();
    uint8_t head[FRAME_HEAD], wl[8], tl[8], mid[4 + 3 + 16 + 8];
    size_t world_n = strlen(world), title_n = qjs_paint_title_bytes();
    uint64_t area = (uint64_t)w * h, layers_n = picture_layers(layers, n, 0);
    int grade = !strcmp(forced, "baseline") ? 0 : !strcmp(forced, "unforced") ? 1 : 2;
    struct iovec v[6];

    DCHECKF(area * 4 == n && (px != NULL || n == 0), "qjs_paint answered %u bytes for a %ux%u surface", n, w, h);
    DCHECKF(framed || area == 0, "a %ux%u picture of a world no frame was painted in", w, h);
    DCHECK(!complete || area != 0, "qjs_paint reported a complete walk over no rendered region");
    DCHECKF(world_n > 0 && (grade == 0) == !strcmp(world, "baseline") && (grade != 2 || !strcmp(forced, "forced")),
            "a picture of world `%s` graded `%s`", world, forced);
    put_u64(wl, world_n);
    put_u64(tl, title_n);
    mid[0] = (uint8_t)grade;
    mid[1] = (uint8_t)framed;
    mid[2] = (uint8_t)complete;
    mid[3] = (uint8_t)loaded;
    for (int i = 0; i < 3; i++) mid[4 + i] = (uint8_t)(qjs_paint_canvas_color() >> (16 - 8 * i));
    put_u64(mid + 7, w);
    put_u64(mid + 15, h);
    put_u64(mid + 23, n);
    CHECK(fflush(stdout) == 0 && fflush(stderr) == 0, "the engine process could not flush its streams");
    put_head(head, ACEP_HEAD + 8 + world_n + 8 + title_n + sizeof mid + n + layers_n, K_PICTURE);
    v[0] = (struct iovec){ head, sizeof head };
    v[1] = (struct iovec){ wl, sizeof wl };
    v[2] = (struct iovec){ (void *)world, world_n };
    v[3] = (struct iovec){ tl, sizeof tl };
    v[4] = (struct iovec){ (void *)title, title_n };
    v[5] = (struct iovec){ mid, sizeof mid };
    write_all(v, 6);
    if (n > 0) {
        struct iovec run = { (void *)px, n };

        write_all(&run, 1);
    }
    CHECK(picture_layers(layers, n, 1) == layers_n, "a picture's layers encoded to two lengths");
}

/* One call's payload and the operands copied out of it, freed together once the entry has run. */
typedef struct {
    uint8_t *payload;
    const uint8_t *at, *end;
    char *owned[32];
    int n_owned;
} Call;

/* The zone's next call; 0 at the channel's end between frames, which is the zone closing it. */
static int call_read(Call *c, uint8_t *kind)
{
    uint8_t len[8];
    uint64_t n;

    if (!read_exact(len, 8, 1)) return 0;
    n = get_u64(len);
    CHECKF(n >= ACEP_HEAD && n < SIZE_MAX, "the zone sent a frame of %llu bytes", (unsigned long long)n);
    c->payload = malloc((size_t)n);
    CHECK(c->payload != NULL, "OOM reading the zone's call");
    read_exact(c->payload, (size_t)n, 0);
    CHECK(!memcmp(c->payload, "ACEP", 4), "the zone's frame carries no ACEP magic");
    CHECKF(c->payload[4] == (ACEP_VERSION & 0xff) && c->payload[5] == ACEP_VERSION >> 8,
           "the zone speaks protocol version %u, where this process speaks %u",
           (unsigned)(c->payload[4] | c->payload[5] << 8), ACEP_VERSION);
    *kind = c->payload[6];
    c->at = c->payload + ACEP_HEAD;
    c->end = c->payload + n;
    c->n_owned = 0;
    return 1;
}

static const uint8_t *take(Call *c, size_t n, const char *what)
{
    const uint8_t *p = c->at;

    CHECKF((size_t)(c->end - c->at) >= n, "the zone's call ends short of its %s", what);
    c->at += n;
    return p;
}

static uint8_t take_u8(Call *c, const char *what) { return *take(c, 1, what); }

static uint64_t take_u64(Call *c, const char *what) { return get_u64(take(c, 8, what)); }

static int take_flag(Call *c, const char *what)
{
    uint8_t b = take_u8(c, what);

    CHECKF(b <= 1, "the zone's %s is %u, neither 0 nor 1", what, b);
    return b;
}

static unsigned take_req(Call *c)
{
    uint64_t v = take_u64(c, "rendezvous id");

    CHECKF(v <= UINT32_MAX, "the zone named the rendezvous %llu, which the engine mints as a u32",
           (unsigned long long)v);
    return (unsigned)v;
}

/* A byte string, copied with a NUL after it; the call owns the copy. */
static char *take_bytes(Call *c, size_t *n, const char *what)
{
    uint64_t len = take_u64(c, what);
    const uint8_t *p = take(c, (size_t)len, what);
    char *s = malloc((size_t)len + 1);

    CHECK(s != NULL, "OOM copying the zone's operand");
    CHECKF(c->n_owned < (int)(sizeof c->owned / sizeof c->owned[0]), "the zone's call carries more operands "
           "than the %zu this process holds per call", sizeof c->owned / sizeof c->owned[0]);
    memcpy(s, p, (size_t)len);
    s[len] = '\0';
    c->owned[c->n_owned++] = s;
    *n = (size_t)len;
    return s;
}

/* A C string operand: a NUL inside it would end it early, which host/engine's str_arg refuses too. */
static char *take_str(Call *c, const char *what)
{
    size_t n;
    char *s = take_bytes(c, &n, what);

    CHECKF(strlen(s) == n, "the zone's %s holds a NUL, which would end it early", what);
    return s;
}

/* A body beside its length: NULL for none (a network error, or an answer carrying no bytes). */
static char *take_body(Call *c, unsigned *len, const char *what)
{
    size_t n;
    char *b;

    if (!take_flag(c, what)) {
        *len = 0;
        return NULL;
    }
    b = take_bytes(c, &n, what);
    CHECKF(n <= UINT32_MAX, "the zone's %s is longer than the entry's length parameter names", what);
    *len = (unsigned)n;
    return b;
}

static void take_identity(Call *c, char *id[IDENTITY])
{
    for (int i = 0; i < IDENTITY; i++) id[i] = take_str(c, "request identity field");
}

static void call_end(Call *c)
{
    CHECKF(c->at == c->end, "%td bytes follow the zone's call", c->end - c->at);
    for (int i = 0; i < c->n_owned; i++) free(c->owned[i]);
    free(c->payload);
}

/* A grant of the platform's room has no reader in the native build: its limit is read from the process's own
   address-space limit and memory cgroups (solver/ram_limit.h), so only the product's ceiling is accepted. */
static void take_room(Call *c)
{
    (void)take_u64(c, "room");
    CHECK(take_u64(c, "ceiling") == UINT64_MAX, "the zone stated a memory ceiling for the native engine, whose "
                                                "limit is its own RLIMIT_AS and memory cgroups (ram_limit.h)");
}

int engine_process_main(void)
{
    Call c;
    uint8_t kind;
    size_t n;
    char *html = NULL;   /* qjs_init's document, which the instance holds until its teardown */
    char **joined = NULL;   /* every qjs_join's document, held as long */
    size_t n_joined = 0;

    CHECK(call_read(&c, &kind) && kind == K_MODULE, "the zone's first message to an engine process is not its "
                                                   "module");
    take_bytes(&c, &n, "compiled module");
    CHECK(n == 0, "the zone sent a compiled module to the native engine, which runs none");
    take_room(&c);
    call_end(&c);
    engine_set_spill_store(&ACEP_SPILL);
    font_platform_set_store(&ACEP_FONTS);
    output_install();
    answer(K_READY, NULL, 0, NULL, 0);
    while (call_read(&c, &kind)) {
        switch (kind) {
        case K_INIT: {
            char *f[INIT_FACTS], *doc = take_bytes(&c, &n, "document");

            CHECK(html == NULL, "the zone initialised the engine process's instance twice");
            CHECKF(n <= UINT32_MAX, "the document is %zu bytes, longer than qjs_init's length names", n);
            for (int i = 0; i < INIT_FACTS; i++) f[i] = take_str(&c, "document fact");
            /* The document leaves the call's ownership, its first operand: the instance keeps it. */
            DCHECK(c.owned[0] == doc, "qjs_init's document is not its call's first operand");
            html = doc;
            c.owned[0] = NULL;
            answer_i32(qjs_init(html, (unsigned)n, f[0], f[1], f[2], f[3], f[4], f[5], f[6], f[7], f[8], f[9],
                                f[10], f[11], f[12], f[13], f[14], f[15], f[16], f[17], f[18], f[19]));
            break;
        }
        case K_LOAD: answer_i32(qjs_load()); break;
        case K_SET_REFERENCED: qjs_set_referenced(take_flag(&c, "peer reference")); answer_unit(); break;
        case K_SET_ARRIVAL: qjs_set_arrival(take_str(&c, "arrival")); answer_unit(); break;
        case K_BEGIN: {
            char *recipes = take_str(&c, "recipes"), *writer = take_str(&c, "writer");

            qjs_begin(recipes, writer);
            answer_unit();
            break;
        }
        case K_STEP: take_room(&c); answer_i32(qjs_step()); break;
        case K_PENDING: answer_string(qjs_pending(), "qjs_pending"); break;
        case K_HOST_REQUESTS: answer_string(qjs_host_requests(), "qjs_host_requests"); break;
        case K_HOST_NOTICES: answer_string(qjs_host_notices(), "qjs_host_notices"); break;
        case K_RESULT: answer_string(qjs_result(), "qjs_result"); break;
        case K_RESULT_NEXT: answer_string(qjs_result_next(), "qjs_result_next"); break;
        case K_PARK_NEXT: answer_string(qjs_park_next(), "qjs_park_next"); break;
        case K_PARK_BLOB: {
            uint64_t i = take_u64(&c, "blob ordinal");
            const uint8_t *bytes;
            uint8_t f[8];

            CHECKF(i <= UINT32_MAX, "the zone asked for park blob %llu, past qjs_park_blob's ordinal",
                   (unsigned long long)i);
            bytes = qjs_park_blob((unsigned)i);
            put_u64(f, qjs_park_blob_bytes());
            answer(K_ANSWER_BYTES, f, sizeof f, (const char *)bytes, qjs_park_blob_bytes());
            break;
        }
        case K_PARK_BLOB_PUT: {
            size_t n;
            char *bytes = take_bytes(&c, &n, "park blob");

            CHECKF(n <= UINT32_MAX, "the zone put a %zu-byte park blob, longer than qjs_park_blob_put's length names",
                   n);
            qjs_park_blob_put(bytes, (unsigned)n);
            answer_unit();
            break;
        }
        case K_SET_ATTACKER_SITE: qjs_set_attacker_site(take_str(&c, "attacker site")); answer_unit(); break;
        case K_SET_BINARY_DIGEST: qjs_set_binary_digest(take_str(&c, "binary digest")); answer_unit(); break;
        case K_RECEIVE_COOKIES: qjs_receive_cookies(take_str(&c, "cookie pairs")); answer_unit(); break;
        case K_REQUEST: {
            char *id[IDENTITY];

            take_identity(&c, id);
            answer_string(qjs_request(id[0], id[1], id[2], id[3], id[4], id[5], id[6], id[7]), "qjs_request");
            break;
        }
        case K_PROVIDE: {
            char *id[IDENTITY], *how, *grants, *reach, *reply, *body;
            unsigned len;

            take_identity(&c, id);
            how = take_str(&c, "how");
            grants = take_str(&c, "grants");
            reach = take_str(&c, "reach");
            reply = take_str(&c, "reply record");
            body = take_body(&c, &len, "reply body");
            qjs_provide(id[0], id[1], id[2], id[3], id[4], id[5], id[6], id[7], how, grants, reach, reply, body, len);
            answer_unit();
            break;
        }
        case K_DECLINE: {
            char *line = take_str(&c, "pending line"), *reason = take_str(&c, "reason");

            qjs_decline(line, reason);
            answer_unit();
            break;
        }
        case K_SURFACE: answer_string(qjs_surface(), "qjs_surface"); break;
        case K_HOST_REPLY: {
            unsigned req = take_req(&c), len;
            char *how = take_str(&c, "how"), *grants = take_str(&c, "grants"), *reach = take_str(&c, "reach");
            char *reply = take_str(&c, "reply record"), *body = take_body(&c, &len, "reply body");

            qjs_host_reply(req, how, grants, reach, reply, body, len);
            answer_unit();
            break;
        }
        case K_HOST_ANSWER: {
            unsigned req = take_req(&c), len;
            char *json = take_str(&c, "answer");
            uint64_t completion = take_u64(&c, "completion type");
            char *body;

            CHECKF(completion <= 1, "the zone's completion type is %llu, neither normal (0) nor throw (1)",
                   (unsigned long long)completion);
            body = take_body(&c, &len, "answer body");
            qjs_host_answer(req, json, (unsigned)completion, body, len);
            answer_unit();
            break;
        }
        case K_HOST_DECLINE: {
            unsigned req = take_req(&c);

            answer_i32(qjs_host_decline(req, take_str(&c, "reason")));
            break;
        }
        case K_REQUEST_PARK: qjs_request_park(); answer_unit(); break;
        case K_PARK_ROOM: qjs_park_room(take_u64(&c, "park room")); answer_unit(); break;
        case K_PAINT: answer_picture(qjs_paint()); break;
        case K_PAINT_DOCUMENT: answer_picture(qjs_paint_document(take_str(&c, "document name"))); break;
        case K_PAINT_SERIAL: answer_string(qjs_paint_serial(take_str(&c, "document name")), "qjs_paint_serial"); break;
        case K_PAINT_AHEAD: {
            uint64_t margin = take_u64(&c, "a margin");
            const uint8_t *bytes;
            uint8_t f[8];

            CHECKF(margin <= INT_MAX, "the zone asked for %llu device pixels past the window", (unsigned long long)margin);
            bytes = qjs_paint_ahead((unsigned)margin);
            put_u64(f, qjs_paint_ahead_bytes());
            answer(K_ANSWER_BYTES, f, sizeof f, (const char *)bytes, qjs_paint_ahead_bytes());
            break;
        }
        case K_REQUEST_PAINT_EVERY_WORLD: qjs_request_paint_every_world(); answer_unit(); break;
        case K_SET_OBSERVED_WORLD: qjs_set_observed_world(); answer_unit(); break;
        case K_PACE_CLOCK: qjs_pace_clock(); answer_unit(); break;
        case K_PACED_WAIT: answer_string(qjs_paced_wait(), "qjs_paced_wait"); break;
        case K_PACED_REACHED: {
            uint64_t bits = take_u64(&c, "the moment real time reached");
            double ms;

            memcpy(&ms, &bits, sizeof ms);
            qjs_paced_reached(ms);
            answer_unit();
            break;
        }
        case K_SET_PRESENTED: qjs_set_presented(); answer_unit(); break;
        case K_SET_POPUPS_ALLOWED: qjs_set_popups_allowed(); answer_unit(); break;
        case K_PERSON_POINTER: {
            char *doc = take_str(&c, "the person's pointer act's document");
            uint64_t kind = take_u64(&c, "the person's pointer act's kind"), n[5];
            double p[6];

            for (int i = 0; i < 6; i++) {
                uint64_t bits = take_u64(&c, "the person's pointer act's point or movement");

                memcpy(&p[i], &bits, sizeof bits);
            }
            for (int i = 0; i < 5; i++) n[i] = take_u64(&c, "the person's pointer act's button, modifiers or number");
            CHECKF(kind <= 3 && n[0] <= 2 && n[1] <= 7 && n[2] <= ENGINE_KEY_ALL && n[3] <= INT32_MAX && n[4] <= UINT32_MAX,
                   "the zone handed a pointer act of kind %llu with button %llu of %llu, modifiers %llu, clicks %llu",
                   (unsigned long long)kind, (unsigned long long)n[0], (unsigned long long)n[1], (unsigned long long)n[2],
                   (unsigned long long)n[3]);
            qjs_person_pointer(doc, (int)kind, p[0], p[1], p[2], p[3], p[4], p[5], (int)n[0], (int)n[1], (int)n[2],
                               (int)n[3], (unsigned)n[4]);
            answer_unit();
            break;
        }
        case K_PERSON_MOVE_WAITING: answer_i32(qjs_person_move_waiting()); break;
        case K_PERSON_WHEEL: {
            char *doc = take_str(&c, "the person's wheel's document");
            double p[6];
            uint64_t modifiers;

            for (int i = 0; i < 6; i++) {
                uint64_t bits = take_u64(&c, "the person's wheel's point or delta");

                memcpy(&p[i], &bits, sizeof bits);
            }
            modifiers = take_u64(&c, "the person's wheel's modifiers");
            CHECKF(modifiers <= ENGINE_KEY_ALL, "the zone handed a wheel modifiers %llu", (unsigned long long)modifiers);
            qjs_person_wheel(doc, p[0], p[1], p[2], p[3], p[4], p[5], (int)modifiers);
            answer_unit();
            break;
        }
        case K_PERSON_TRAVERSE: {
            int64_t delta = (int64_t)take_u64(&c, "the person's traversal delta");

            CHECKF(delta != 0 && delta >= INT32_MIN && delta <= INT32_MAX,
                   "the zone handed a history traversal by %lld, which is no non-zero 32-bit delta",
                   (long long)delta);
            qjs_person_traverse((int)delta);
            answer_unit();
            break;
        }
        case K_PERSON_FRAGMENT: qjs_person_fragment(take_str(&c, "the person's fragment address")); answer_unit(); break;
        case K_PERSON_COMMAND: qjs_person_command(take_str(&c, "the person's command")); answer_unit(); break;
        case K_SET_SEEN: qjs_set_seen(take_str(&c, "how the root was asked for")); answer_unit(); break;
        case K_SET_READERS: qjs_set_readers(take_str(&c, "the readers of the page's state")); answer_unit(); break;
        case K_WATCH_PROOF: qjs_watch_proof(take_str(&c, "a proof's marker")); answer_unit(); break;
        case K_SEAT_HISTORY_ENTRY: qjs_seat_history_entry(take_str(&c, "a history entry")); answer_unit(); break;
        case K_PERSON_KEY: {
            int pressed = take_flag(&c, "the person's key's pressed flag");
            char *key = take_str(&c, "the person's key value"), *code = take_str(&c, "the person's code value");
            char *text = take_str(&c, "the person's key text");
            uint64_t v[3];

            for (int i = 0; i < 3; i++) {
                v[i] = take_u64(&c, "the person's key's location, keyCode or modifiers");
                CHECKF(v[i] <= INT32_MAX, "the zone handed a key field of %llu", (unsigned long long)v[i]);
            }
            qjs_person_key(pressed, key, code, text, (int)v[0], (int)v[1], (int)v[2],
                           take_flag(&c, "the person's key's repeat flag"));
            answer_unit();
            break;
        }
        case K_PERSON_LEAVE: {
            uint64_t closed = take_u64(&c, "whether the person closed the window");

            CHECKF(closed <= 1, "the zone handed a leave whose closed flag is %llu", (unsigned long long)closed);
            qjs_person_leave((int)closed);
            answer_unit();
            break;
        }
        case K_SET_REPLAYS_PERSON: qjs_set_replays_person(); answer_unit(); break;
        case K_PERSON_ACT: answer_string(qjs_person_act(take_str(&c, "a relayed act record")), "qjs_person_act"); break;
        case K_PERSON_ENDED: qjs_person_ended(); answer_unit(); break;
        case K_PERSON_NAVIGATE: qjs_person_navigate(); answer_unit(); break;
        case K_PERSON_QUIT: qjs_person_quit(); answer_unit(); break;
        case K_PERSON_DISPLAY:
            answer_string(qjs_person_display(take_str(&c, "display reading lines")), "qjs_person_display");
            break;
        case K_APPLY_VIEW_STATE: qjs_apply_view_state(take_str(&c, "view-state records")); answer_unit(); break;
        case K_PERSON_HIT_INTENT: answer_string(qjs_person_hit_intent(), "qjs_person_hit_intent"); break;
        case K_PERSON_RESIZE:
            answer_string(qjs_person_resize(take_str(&c, "display reading lines")), "qjs_person_resize");
            break;
        case K_ADOPT_ENVIRONMENT:
            answer_string(qjs_adopt_environment(take_str(&c, "environment lines")), "qjs_adopt_environment");
            break;
        case K_ROUTE: {
            char *record = take_str(&c, "routed record"), *sender = take_str(&c, "sender origin");
            char due[24], sent[24];

            snprintf(due, sizeof due, "%lld", (long long)(int64_t)take_u64(&c, "due point"));
            snprintf(sent, sizeof sent, "%llu", (unsigned long long)take_u64(&c, "sender clock"));
            qjs_route(record, sender, due, sent);
            answer_unit();
            break;
        }
        case K_WORLD_GONE: qjs_world_gone(take_str(&c, "world")); answer_unit(); break;
        case K_NOVELTY_LEARN: qjs_novelty_learn(take_str(&c, "known-identity text")); answer_unit(); break;
        case K_NOVELTY_TAKE: answer_string(qjs_novelty_take(), "qjs_novelty_take"); break;
        case K_RECORD_TAKE: answer_string(qjs_record_take(), "qjs_record_take"); break;
        case K_LEVEL1_ACCOUNT: answer_string(qjs_level1_account(), "qjs_level1_account"); break;
        case K_PERFORM: {
            char *token = take_str(&c, "rendezvous token"), *record = take_str(&c, "operation record");
            char due[24], sent[24];

            snprintf(due, sizeof due, "%lld", (long long)(int64_t)take_u64(&c, "due point"));
            snprintf(sent, sizeof sent, "%llu", (unsigned long long)take_u64(&c, "asking clock"));
            qjs_perform(token, record, due, sent);
            answer_unit();
            break;
        }
        case K_HOST_ANSWER_REMOTE: {
            unsigned req = take_req(&c);
            char *world = take_str(&c, "answering world"), *marks = take_str(&c, "answering marks");
            char *sent = take_str(&c, "answering clock");

            answer_i32(qjs_host_answer_remote(req, world, marks, sent, take_str(&c, "completion")));
            break;
        }
        case K_HOST_ANSWERS_EXHAUSTED: qjs_host_answers_exhausted(take_req(&c)); answer_unit(); break;
        case K_JOIN: {
            char *f[INIT_FACTS], *arrival, *doc = take_bytes(&c, &n, "joined document");

            CHECK(html != NULL, "the zone joined a document to an engine process it never initialised");
            CHECKF(n <= UINT32_MAX, "the joined document is %zu bytes, longer than qjs_join's length names", n);
            for (int i = 0; i < INIT_FACTS; i++) f[i] = take_str(&c, "joined document fact");
            arrival = take_str(&c, "joined document's arrival");
            /* The document leaves the call's ownership, as qjs_init's does: the agent keeps it until teardown. */
            DCHECK(c.owned[0] == doc, "qjs_join's document is not its call's first operand");
            c.owned[0] = NULL;
            joined = realloc(joined, (n_joined + 1) * sizeof *joined);
            CHECK(joined != NULL, "the engine process ran out of memory holding a joined document");
            joined[n_joined++] = doc;
            answer_i32(qjs_join(doc, (unsigned)n, f[0], f[1], f[2], f[3], f[4], f[5], f[6], f[7], f[8], f[9],
                                f[10], f[11], f[12], f[13], f[14], f[15], f[16], f[17], f[18], f[19], arrival));
            break;
        }
        case K_TEARDOWN:
            call_end(&c);
            qjs_teardown();
            free(html);
            for (size_t i = 0; i < n_joined; i++) free(joined[i]);
            free(joined);
            answer_unit();
            return 0;
        default:
            CHECK_FAILF("the zone sent a call of kind %#x, which is no call or one only a storage request awaits",
                        kind);
        }
        call_end(&c);
    }
    free(html);
    for (size_t i = 0; i < n_joined; i++) free(joined[i]);
    free(joined);
    return 0;
}
#endif
