/* The string domain: a product automaton over compiled RegExp programs and literal-occurrence tokens that
 * proposes a String every member accepts or rejects as asked (libregexp.h states the API). Included by
 * libregexp.c, whose program format, opcode table and character predicates it reads.
 *
 * A program is read as an NFA whose configuration is its program counter and its registers: captures are
 * dropped, since a test asks only whether a match exists, and a position register (set_char_pos) is reduced
 * to whether no unit was read since it was set, which is all check_advance and the loop's advance check ask.
 * A counter in a loop's optional region that cannot reach zero within a String's length (JS_STRING_LEN_MAX
 * units) is collapsed to one value, which leaves every program's language exact over Strings. Each member's
 * set of configurations is a state of its subset construction; the product of those states, with the last
 * unit read, is searched breadth first, so the witness is a shortest String the members admit over the
 * caller's alphabet. A payload (lre_domain_set_payload) is one edge of that search, taken once, which reads every
 * one of its units. The search proposes; the caller's program decides by running on the witness. */

/* A String's length is at most quickjs.c's JS_STRING_LEN_MAX, below 2^30 units, so no loop iterates more often. */
#define LRE_DOM_UNITS_MAX     (1u << 30)
/* A position register set with no unit read since, and one set before the last unit read. Counters never
   take these values: a counter is at most INT32_MAX. */
#define LRE_DOM_POS_HERE      0xFFFFFFFFu
#define LRE_DOM_POS_BEFORE    0xFFFFFFFEu
#define LRE_DOM_NO_UNIT       0xFFFFFFFFu
/* What the closure is told about the unit after the cursor: a unit, the end of the String, or nothing (the
   head of an open-tailed value, which any continuation follows). */
#define LRE_DOM_NEXT_END      0xFFFFFFFFu
#define LRE_DOM_NEXT_ANY      0xFFFFFFFEu

/* Where a state stands to the payload: not read yet, inside it, at its end, or past that. */
enum { LRE_DOM_PAY_AHEAD = 0, LRE_DOM_PAY_IN, LRE_DOM_PAY_END, LRE_DOM_PAY_PAST };
/* The capture a payload is read by, as a configuration's last register: not begun, begun at the payload's first unit,
   ended at its last. */
enum { LRE_DOM_CAP_NONE = 0, LRE_DOM_CAP_OPEN, LRE_DOM_CAP_DONE };

enum { LRE_DOM_LIVE = 0, LRE_DOM_MATCHED = 1, LRE_DOM_EMPTY = 2 };

typedef struct {
    uint8_t *bc;          /* the whole program, header included; owned */
    const uint8_t *body;  /* its first opcode */
    int body_len, nreg;   /* `nreg` counts the capture's register where `cap` is stated */
    int cap;              /* the capture that reads the payload, -1 for none */
    bool unicode, want;
} LREDomProg;

typedef struct {
    uint32_t *u;          /* the token's units; owned */
    int *fail;            /* its KMP failure function; owned */
    int n;
    bool holds, last;
    uint32_t lo, hi;      /* hi UINT32_MAX for no upper bound */
    /* The search's start: the least index an occurrence may begin at to be read, or for a `last` token the
       greatest (UINT32_MAX for none); an occurrence outside it is not the token's. */
    uint32_t start;
    uint32_t sat;         /* the position past which no threshold is distinguished */
} LREDomTok;

typedef struct { uint32_t parent, unit, off, len; } LREDomNode;

struct LREDomain {
    LREDomProg *prog;
    int nprog;
    LREDomTok *tok;
    int ntok;
    uint32_t lead;
    bool open_tail;
    bool nonempty;        /* a whole value holds a unit past the lead: the String is not "" */
    uint32_t *pay;        /* the payload's units, owned; NULL for none */
    int npay;
    uint32_t *alpha;      /* candidate units, preference order; owned */
    int nalpha;
    uint32_t *rep;        /* one representative of each class of `alpha` the members cannot tell apart */
    int nrep;
    bool classed;         /* `rep` is computed, by the search's first step */
    /* The search's own work, lifetime: configurations visited, state words written, hashed and compared, and
       program bytes the class partition read. What the caller charges the search by (lre_domain_work). */
    uint64_t work;
    /* The search: states in `arena`, nodes in BFS order, `head` the next node to expand. */
    uint8_t *arena;
    size_t arena_len, arena_cap;
    LREDomNode *node;
    uint32_t nnode, node_cap, head;
    uint32_t *hash;       /* open addressing over node indices + 1; 0 is empty */
    uint32_t hash_cap;
    int found;            /* -1 searching, 0 exhausted, 1 found at `found_at` */
    uint32_t found_at;
    uint32_t *wit;
    int nwit;
    /* A check of a given String (lre_domain_check_begin): its units, how many are read, and the state reached. */
    uint32_t *chk_u, *chk_w;
    uint32_t chk_n, chk_at;
    size_t chk_wn, chk_wcap;
    /* Scratch for one closure: configurations to visit, the visited set and the readers it reached. */
    uint32_t *cbuf, *rbuf;
    size_t cbuf_len, cbuf_cap, rbuf_len, rbuf_cap;
    uint32_t *vset;
    uint32_t vset_cap, vset_n;
    bool oom;
};

static void *lre_dom_grow(LREDomain *d, void *p, size_t *cap, size_t need, size_t elt)
{
    size_t nc = *cap ? *cap : 16;
    void *q;

    if (need <= *cap) return p;
    while (nc < need) nc *= 2;
    q = realloc(p, nc * elt);
    if (!q) { d->oom = true; return p; }
    *cap = nc;
    return q;
}

LREDomain *lre_domain_new(uint32_t lead, bool open_tail)
{
    LREDomain *d = calloc(1, sizeof *d);

    if (!d) return NULL;
    d->lead = lead;
    d->open_tail = open_tail;
    d->found = -1;
    return d;
}

void lre_domain_set_nonempty(LREDomain *d)
{
    DCHECK(!d->classed, "a string domain was told its value is not empty after its search began");
    d->nonempty = true;
}

void lre_domain_free(LREDomain *d)
{
    if (!d) return;
    for (int i = 0; i < d->nprog; i++) free(d->prog[i].bc);
    for (int i = 0; i < d->ntok; i++) { free(d->tok[i].u); free(d->tok[i].fail); }
    free(d->prog); free(d->tok); free(d->pay); free(d->alpha); free(d->rep);
    free(d->arena); free(d->node); free(d->hash); free(d->wit); free(d->chk_u); free(d->chk_w);
    free(d->cbuf); free(d->rbuf); free(d->vset);
    free(d);
}

/* Whether the program reads only what a regular automaton can: no lookaround, no backreference, no backward
   read, and a search from every index (not sticky). */
static bool lre_dom_expressible(const uint8_t *body, int len)
{
    for (int pos = 0; pos < len; pos += re_ins_len(body, pos)) {
        switch (body[pos]) {
        case REOP_lookahead: case REOP_negative_lookahead:
        case REOP_lookahead_match: case REOP_negative_lookahead_match:
        case REOP_back_reference: case REOP_back_reference_i:
        case REOP_backward_back_reference: case REOP_backward_back_reference_i:
        case REOP_prev:
            return false;
        default:
            break;
        }
    }
    return true;
}

int lre_domain_add_program(LREDomain *d, const uint8_t *bc_buf, int bc_len, bool match)
{
    LREDomProg *p;
    int len;

    DCHECK(d->found < 0 && d->nnode == 0, "a member was added to a string domain whose search had begun");
    CHECK(bc_len >= RE_HEADER_LEN && lre_check_bytecode(bc_buf, bc_len) == 0,
          "a string domain was handed a buffer that is not a compiled program");
    len = (int)get_u32(bc_buf + RE_HEADER_BYTECODE_LEN);
    if (lre_get_flags(bc_buf) & LRE_FLAG_STICKY) return 0;
    if (!lre_dom_expressible(bc_buf + RE_HEADER_LEN, len)) return 0;
    p = realloc(d->prog, (size_t)(d->nprog + 1) * sizeof *p);
    if (!p) return LRE_RET_MEMORY_ERROR;
    d->prog = p;
    p = &d->prog[d->nprog];
    p->bc = malloc((size_t)bc_len);
    if (!p->bc) return LRE_RET_MEMORY_ERROR;
    memcpy(p->bc, bc_buf, (size_t)bc_len);
    p->body = p->bc + RE_HEADER_LEN;
    p->body_len = len;
    p->nreg = (int)get_u32(bc_buf + RE_HEADER_REGISTER_COUNT);
    p->unicode = (lre_get_flags(bc_buf) & (LRE_FLAG_UNICODE | LRE_FLAG_UNICODE_SETS)) != 0;
    p->want = match;
    p->cap = -1;
    d->nprog++;
    return 1;
}

int lre_domain_set_payload(LREDomain *d, const uint32_t *units, int n, int prog, int cap)
{
    DCHECK(d->nnode == 0 && !d->pay && !d->open_tail, "a payload was set twice, late, or in a head no value ends");
    DCHECK(n > 0 && (prog < 0 || (prog < d->nprog && cap >= 0)), "a payload holds no unit, or names no member");
    if (!(d->pay = malloc((size_t)n * sizeof *d->pay))) return LRE_RET_MEMORY_ERROR;
    memcpy(d->pay, units, (size_t)n * sizeof *units);
    d->npay = n;
    if (prog >= 0) {
        d->prog[prog].cap = cap;
        d->prog[prog].nreg++;
    }
    return 0;
}

int lre_domain_add_token(LREDomain *d, const uint32_t *units, int n, bool holds, bool last, uint32_t start,
                         uint32_t lo, uint32_t hi)
{
    LREDomTok *t;
    uint32_t top, wtop;

    DCHECK(d->found < 0 && d->nnode == 0, "a member was added to a string domain whose search had begun");
    DCHECK(n > 0 && lo <= hi, "a token member was given no units or an empty index range");
    DCHECK(!holds || (last ? hi <= start : lo >= start),
           "a token member's occurrence range lies outside the indices its search reads");
    t = realloc(d->tok, (size_t)(d->ntok + 1) * sizeof *t);
    if (!t) return LRE_RET_MEMORY_ERROR;
    d->tok = t;
    t = &d->tok[d->ntok];
    t->u = malloc((size_t)n * sizeof *t->u);
    t->fail = malloc((size_t)n * sizeof *t->fail);
    if (!t->u || !t->fail) { free(t->u); free(t->fail); return LRE_RET_MEMORY_ERROR; }
    memcpy(t->u, units, (size_t)n * sizeof *t->u);
    t->fail[0] = 0;
    for (int i = 1, k = 0; i < n; i++) {
        while (k > 0 && units[i] != units[k]) k = t->fail[k - 1];
        if (units[i] == units[k]) k++;
        t->fail[i] = k;
    }
    t->n = n;
    t->holds = holds;
    t->last = last;
    t->lo = lo;
    t->hi = hi;
    /* A start past every String's length reads no occurrence for a first token and every one for a last. */
    t->start = start < LRE_DOM_UNITS_MAX ? start : last ? UINT32_MAX : LRE_DOM_UNITS_MAX;
    top = hi != UINT32_MAX ? hi + 1 : lo;
    wtop = last ? (start != UINT32_MAX ? start + 1 : 0) : start;
    if (wtop > top) top = wtop;
    t->sat = (lo > top ? lo : top) + (uint32_t)n + 1;
    d->ntok++;
    return 1;
}

/* ---- One program over one unit -------------------------------------------------------------------------- */

static bool lre_dom_range_holds(const uint8_t *pc, int n, uint32_t c, bool wide)
{
    for (int i = 0; i < n; i++) {
        uint32_t lo = wide ? get_u32(pc + 8 * i) : get_u16(pc + 4 * i);
        uint32_t hi = wide ? get_u32(pc + 8 * i + 4) : get_u16(pc + 4 * i + 2);

        if (!wide && i == n - 1 && hi == 0xffff) hi = 0xFFFFFFFFu;   /* re_emit_range's 0xffff is +infinity */
        if (c >= lo && c <= hi) return true;
    }
    return false;
}

/* Whether the reading opcode at `pc` accepts the unit `c`, as lre_exec_backtrack's arm for it decides. */
static bool lre_dom_reads(const LREDomProg *p, const uint8_t *pc, uint32_t c)
{
    int op = pc[0];
    uint32_t cc = c;

    switch (op) {
    case REOP_char: return get_u16(pc + 1) == c;
    case REOP_char32: return get_u32(pc + 1) == c;
    case REOP_char_i: return get_u16(pc + 1) == (uint32_t)lre_canonicalize(c, p->unicode);
    case REOP_char32_i: return get_u32(pc + 1) == (uint32_t)lre_canonicalize(c, p->unicode);
    case REOP_dot: return !is_line_terminator(c);
    case REOP_any: return true;
    case REOP_space: return lre_is_space(c);
    case REOP_not_space: return !lre_is_space(c);
    case REOP_range_i: case REOP_range32_i:
        cc = (uint32_t)lre_canonicalize(c, p->unicode);
        /* fall through */
    case REOP_range: case REOP_range32:
        return lre_dom_range_holds(pc + 3, get_u16(pc + 1), cc, op == REOP_range32 || op == REOP_range32_i);
    default:
        DFAIL("a string domain asked a non-reading opcode whether it reads a unit");
        return false;
    }
}

static bool lre_dom_is_reader(int op)
{
    switch (op) {
    case REOP_char: case REOP_char_i: case REOP_char32: case REOP_char32_i: case REOP_dot: case REOP_any:
    case REOP_space: case REOP_not_space: case REOP_range: case REOP_range_i: case REOP_range32:
    case REOP_range32_i:
        return true;
    default:
        return false;
    }
}

static bool lre_dom_is_word(uint32_t c, bool ignore_case)
{
    if (c < 256) return lre_is_word_byte((uint8_t)c) != 0;
    return ignore_case && (c == 0x017f || c == 0x212a);
}

/* Visited-set membership for one closure, over configurations of `w` words. Answers true where `cfg` was
   already visited, else records it. */
static bool lre_dom_seen(LREDomain *d, const uint32_t *cfg, int w)
{
    uint64_t h = 1469598103934665603ull;
    uint32_t i;

    for (int k = 0; k < w; k++) h = (h ^ cfg[k]) * 1099511628211ull;
    if (2 * (d->vset_n + 1) > d->vset_cap) {
        uint32_t nc = d->vset_cap ? 2 * d->vset_cap : 64, *nv = calloc(nc, sizeof *nv), old = d->vset_cap;

        if (!nv) { d->oom = true; return true; }
        for (uint32_t j = 0; j < old; j++) {
            uint32_t e = d->vset[j], k;
            uint64_t g = 1469598103934665603ull;

            if (!e) continue;
            for (int q = 0; q < w; q++) g = (g ^ d->cbuf[(size_t)(e - 1) * (size_t)w + (size_t)q]) * 1099511628211ull;
            for (k = (uint32_t)g & (nc - 1); nv[k]; k = (k + 1) & (nc - 1)) {}
            nv[k] = e;
        }
        free(d->vset);
        d->vset = nv;
        d->vset_cap = nc;
    }
    for (i = (uint32_t)h & (d->vset_cap - 1); d->vset[i]; i = (i + 1) & (d->vset_cap - 1))
        if (!memcmp(d->cbuf + (size_t)(d->vset[i] - 1) * (size_t)w, cfg, (size_t)w * sizeof *cfg)) return true;
    return false;
}

/* Appends `cfg` to the closure's visit list unless visited; the list doubles as the visited set's store. */
static void lre_dom_push(LREDomain *d, const uint32_t *cfg, int w)
{
    size_t at = d->cbuf_len;

    d->cbuf = lre_dom_grow(d, d->cbuf, &d->cbuf_cap, (at + 1) * (size_t)w, sizeof *d->cbuf);
    if (d->oom) return;
    memcpy(d->cbuf + at * (size_t)w, cfg, (size_t)w * sizeof *cfg);
    if (lre_dom_seen(d, d->cbuf + at * (size_t)w, w)) return;
    {
        uint64_t h = 1469598103934665603ull;
        uint32_t i;

        for (int k = 0; k < w; k++) h = (h ^ cfg[k]) * 1099511628211ull;
        for (i = (uint32_t)h & (d->vset_cap - 1); d->vset[i]; i = (i + 1) & (d->vset_cap - 1)) {}
        d->vset[i] = (uint32_t)at + 1;
        d->vset_n++;
    }
    d->cbuf_len = at + 1;
}

/* The epsilon closure of the configurations `kset` (`n` of them, `w` words each: the offset, then the
   registers) at a cursor `at0` (no unit read yet) after unit `prev`, with `next` the unit after the cursor
   (or LRE_DOM_NEXT_END / LRE_DOM_NEXT_ANY), and `begins` and `ends` whether the payload's first unit is that next one
   and its last the one before. Leaves in `rbuf` the configurations standing at a reading opcode
   and answers whether one reached `match`. Mirrors lre_exec_backtrack's arm for each opcode. */
static bool lre_dom_closure(LREDomain *d, const LREDomProg *p, const uint32_t *kset, size_t n, bool at0,
                            uint32_t prev, uint32_t next, bool begins, bool ends)
{
    const int w = 1 + p->nreg;
    uint32_t cfg[1 + 256], *c2;
    bool matched = false;
    size_t visit = 0;

    CHECK(p->nreg <= 256, "a string domain was handed a program with more registers than its scratch holds");
    d->cbuf_len = 0;
    d->rbuf_len = 0;
    d->vset_n = 0;
    if (d->vset) memset(d->vset, 0, d->vset_cap * sizeof *d->vset);
    for (size_t i = 0; i < n; i++) lre_dom_push(d, kset + i * (size_t)w, w);
    while (visit < d->cbuf_len && !d->oom && !matched) {
        const uint8_t *pc;
        int op, nxt;

        memcpy(cfg, d->cbuf + visit * (size_t)w, (size_t)w * sizeof *cfg);
        visit++;
        d->work += (uint64_t)w;
        pc = p->body + cfg[0];
        op = pc[0];
        nxt = (int)cfg[0] + re_ins_len(p->body, (int)cfg[0]);
        c2 = cfg + 1;
        if (lre_dom_is_reader(op)) {
            d->rbuf = lre_dom_grow(d, d->rbuf, &d->rbuf_cap, (d->rbuf_len + 1) * (size_t)w, sizeof *d->rbuf);
            if (d->oom) break;
            memcpy(d->rbuf + d->rbuf_len * (size_t)w, cfg, (size_t)w * sizeof *cfg);
            d->rbuf_len++;
            continue;
        }
        switch (op) {
        case REOP_match:
            matched = p->cap < 0 || c2[p->nreg - 1] == LRE_DOM_CAP_DONE;
            break;
        case REOP_goto:
            cfg[0] = (uint32_t)(nxt + (int)get_u32(pc + 1));
            lre_dom_push(d, cfg, w);
            break;
        case REOP_split_goto_first: case REOP_split_next_first:
            {
                uint32_t a = (uint32_t)nxt, b = (uint32_t)(nxt + (int)get_u32(pc + 1));

                cfg[0] = a; lre_dom_push(d, cfg, w);
                cfg[0] = b; lre_dom_push(d, cfg, w);
            }
            break;
        case REOP_line_start: case REOP_line_start_m:
            if (at0 || (op == REOP_line_start_m && is_line_terminator(prev))) {
                cfg[0] = (uint32_t)nxt; lre_dom_push(d, cfg, w);
            }
            break;
        case REOP_line_end: case REOP_line_end_m:
            if (next == LRE_DOM_NEXT_END ||
                (op == REOP_line_end_m && next != LRE_DOM_NEXT_ANY && is_line_terminator(next))) {
                cfg[0] = (uint32_t)nxt; lre_dom_push(d, cfg, w);
            }
            break;
        case REOP_word_boundary: case REOP_word_boundary_i:
        case REOP_not_word_boundary: case REOP_not_word_boundary_i:
            {
                bool ic = op == REOP_word_boundary_i || op == REOP_not_word_boundary_i;
                bool is_b = op == REOP_word_boundary || op == REOP_word_boundary_i;
                bool v1 = !at0 && lre_dom_is_word(prev, ic), v2;

                if (next == LRE_DOM_NEXT_ANY) break;   /* the continuation decides it */
                v2 = next != LRE_DOM_NEXT_END && lre_dom_is_word(next, ic);
                if (!(v1 ^ v2 ^ is_b)) { cfg[0] = (uint32_t)nxt; lre_dom_push(d, cfg, w); }
            }
            break;
        case REOP_save_start: case REOP_save_end:
            if (p->cap >= 0 && (uint32_t)p->cap == re_get_idx(pc + 1)) {   /* it reads the payload, whole and alone */
                uint32_t *r = &c2[p->nreg - 1];

                if (op == REOP_save_start ? !begins : !ends || *r != LRE_DOM_CAP_OPEN) break;
                *r = op == REOP_save_start ? LRE_DOM_CAP_OPEN : LRE_DOM_CAP_DONE;
            }
            /* fall through */
        case REOP_save_reset:
            cfg[0] = (uint32_t)nxt; lre_dom_push(d, cfg, w);
            break;
        case REOP_set_i32:
            c2[re_get_idx(pc + 1)] = get_u32(pc + 1 + RE_IDX_SZ);
            cfg[0] = (uint32_t)nxt; lre_dom_push(d, cfg, w);
            break;
        case REOP_set_char_pos:
            c2[re_get_idx(pc + 1)] = LRE_DOM_POS_HERE;
            cfg[0] = (uint32_t)nxt; lre_dom_push(d, cfg, w);
            break;
        case REOP_check_advance:
            if (c2[re_get_idx(pc + 1)] != LRE_DOM_POS_HERE) { cfg[0] = (uint32_t)nxt; lre_dom_push(d, cfg, w); }
            break;
        case REOP_loop:
            {
                uint32_t r = re_get_idx(pc + 1), v = c2[r] - 1;

                c2[r] = v;
                cfg[0] = v != 0 ? (uint32_t)(nxt + (int)get_u32(pc + 1 + RE_IDX_SZ)) : (uint32_t)nxt;
                lre_dom_push(d, cfg, w);
            }
            break;
        case REOP_loop_split_goto_first: case REOP_loop_split_next_first:
        case REOP_loop_check_adv_split_goto_first: case REOP_loop_check_adv_split_next_first:
            {
                uint32_t r = re_get_idx(pc + 1), limit = get_u32(pc + 1 + RE_IDX_SZ), v = c2[r] - 1;
                int rel = (int)get_u32(pc + 1 + RE_IDX_SZ + 4);
                bool adv = op == REOP_loop_check_adv_split_goto_first || op == REOP_loop_check_adv_split_next_first;

                /* A counter in the optional region that cannot reach zero within a String is one value. */
                if (v < limit && v > LRE_DOM_UNITS_MAX) v = limit - 1;
                c2[r] = v;
                if (v > limit) {
                    cfg[0] = (uint32_t)(nxt + rel); lre_dom_push(d, cfg, w);
                    break;
                }
                if (adv && c2[r + 1] == LRE_DOM_POS_HERE && v != limit) break;
                cfg[0] = (uint32_t)nxt; lre_dom_push(d, cfg, w);
                if (v != 0) { cfg[0] = (uint32_t)(nxt + rel); lre_dom_push(d, cfg, w); }
            }
            break;
        default:
            DFAIL("a string domain's closure reached an opcode lre_dom_expressible admits and it does not read");
            break;
        }
    }
    return matched;
}

/* ---- The product state ---------------------------------------------------------------------------------- */

/* A state is words: the units read (saturated at 2), the last unit, and where the payload stands; per program its status, its count of
   configurations and the configurations, sorted; per token its status, its KMP state and its position. */
#define LRE_DOM_HEAD 3
typedef struct { uint32_t *w; size_t n, cap; } LREDomWords;

static void lre_dom_words_put(LREDomain *d, LREDomWords *s, uint32_t v)
{
    s->w = lre_dom_grow(d, s->w, &s->cap, s->n + 1, sizeof *s->w);
    if (!d->oom) s->w[s->n++] = v;
    d->work++;
}

static int lre_dom_cfg_cmp(const void *a, const void *b, int w)
{
    return memcmp(a, b, (size_t)w * sizeof(uint32_t));
}

/* Sorts the `n` configurations of `w` words at `v` and drops repeats; answers how many remain. */
static size_t lre_dom_canon(uint32_t *v, size_t n, int w)
{
    size_t out = 0;

    for (size_t i = 1; i < n; i++) {   /* insertion sort: a subset state is small */
        uint32_t tmp[1 + 256];
        size_t j = i;

        memcpy(tmp, v + i * (size_t)w, (size_t)w * sizeof *tmp);
        while (j > 0 && lre_dom_cfg_cmp(v + (j - 1) * (size_t)w, tmp, w) > 0) {
            memcpy(v + j * (size_t)w, v + (j - 1) * (size_t)w, (size_t)w * sizeof *tmp);
            j--;
        }
        memcpy(v + j * (size_t)w, tmp, (size_t)w * sizeof *tmp);
    }
    for (size_t i = 0; i < n; i++)
        if (!out || lre_dom_cfg_cmp(v + (out - 1) * (size_t)w, v + i * (size_t)w, w))
            memmove(v + (out++) * (size_t)w, v + i * (size_t)w, (size_t)w * sizeof *v);
    return out;
}

/* The root: nothing read, every program at its first opcode with zeroed registers, every token unseen. */
static void lre_dom_root(LREDomain *d, LREDomWords *s)
{
    lre_dom_words_put(d, s, 0);
    lre_dom_words_put(d, s, LRE_DOM_NO_UNIT);
    lre_dom_words_put(d, s, LRE_DOM_PAY_AHEAD);
    for (int i = 0; i < d->nprog; i++) {
        lre_dom_words_put(d, s, LRE_DOM_LIVE);
        lre_dom_words_put(d, s, 1);
        for (int k = 0; k <= d->prog[i].nreg; k++) lre_dom_words_put(d, s, 0);
    }
    for (int i = 0; i < d->ntok; i++) {
        lre_dom_words_put(d, s, LRE_DOM_LIVE);
        lre_dom_words_put(d, s, 0);
        lre_dom_words_put(d, s, 0);
    }
}

/* The state after reading `c` from the state at `in`, into `out`, `pay` where the payload then stands; false where a member can no longer be met
   on any extension (a program that must reject has matched, one that must match can no longer, a token
   occurred where it may not). */
static bool lre_dom_advance(LREDomain *d, const uint32_t *in, uint32_t c, uint32_t pay, LREDomWords *out)
{
    uint32_t nread = in[0], prev = in[1];
    const bool begins = in[2] == LRE_DOM_PAY_AHEAD && pay != LRE_DOM_PAY_AHEAD, ends = in[2] == LRE_DOM_PAY_END;
    size_t at = LRE_DOM_HEAD;

    out->n = 0;
    lre_dom_words_put(d, out, nread < 2 ? nread + 1 : 2);
    lre_dom_words_put(d, out, c);
    lre_dom_words_put(d, out, pay);
    for (int i = 0; i < d->nprog && !d->oom; i++) {
        const LREDomProg *p = &d->prog[i];
        const int w = 1 + p->nreg;
        uint32_t st = in[at], n = in[at + 1];
        size_t base, kept = 0;

        if (st != LRE_DOM_LIVE) {
            lre_dom_words_put(d, out, st);
            lre_dom_words_put(d, out, 0);
            at += 2;
            continue;
        }
        if (lre_dom_closure(d, p, in + at + 2, n, nread == 0, prev, c, begins, ends)) {
            if (!p->want) return false;
            lre_dom_words_put(d, out, LRE_DOM_MATCHED);
            lre_dom_words_put(d, out, 0);
            at += 2 + (size_t)n * (size_t)w;
            continue;
        }
        lre_dom_words_put(d, out, LRE_DOM_LIVE);
        lre_dom_words_put(d, out, 0);
        base = out->n;
        for (size_t r = 0; r < d->rbuf_len; r++) {
            const uint32_t *cfg = d->rbuf + r * (size_t)w;

            if (!lre_dom_reads(p, p->body + cfg[0], c)) continue;
            for (int k = 0; k < w; k++) {
                uint32_t v = cfg[k];

                if (k == 0) v = (uint32_t)((int)cfg[0] + re_ins_len(p->body, (int)cfg[0]));
                else if (v == LRE_DOM_POS_HERE) v = LRE_DOM_POS_BEFORE;
                lre_dom_words_put(d, out, v);
            }
            kept++;
        }
        if (d->oom) return false;
        kept = lre_dom_canon(out->w + base, kept, w);
        out->n = base + kept * (size_t)w;
        out->w[base - 1] = (uint32_t)kept;
        if (!kept) {
            if (p->want) return false;
            out->w[base - 2] = LRE_DOM_EMPTY;
        }
        at += 2 + (size_t)n * (size_t)w;
    }
    for (int i = 0; i < d->ntok && !d->oom; i++) {
        const LREDomTok *t = &d->tok[i];
        uint32_t st = in[at], k = in[at + 1], pos = in[at + 2];

        at += 3;
        while (k > 0 && (k == (uint32_t)t->n || t->u[k] != c)) k = (uint32_t)t->fail[k - 1];
        if (t->u[k] == c) k++;
        if (pos < t->sat) pos++;
        /* A saturated position starts the occurrence past `lo`, past the search's start and, where there is one,
           past `hi`. An occurrence the search does not read (before its start, or after it for a `last` token)
           changes nothing. */
        if (k == (uint32_t)t->n &&
            (t->last ? t->start == UINT32_MAX || (pos < t->sat && pos - (uint32_t)t->n <= t->start)
                     : pos >= t->sat || pos - (uint32_t)t->n >= t->start)) {
            uint32_t start = pos - (uint32_t)t->n;
            bool in_range = pos < t->sat ? start >= t->lo && start <= t->hi : t->hi == UINT32_MAX;

            if (!t->holds) return false;
            if (!t->last) {
                if (st == LRE_DOM_LIVE) {
                    if (!in_range) return false;
                    st = LRE_DOM_MATCHED;
                }
            } else {
                if (!in_range && (pos >= t->sat || start > t->hi)) return false;
                if (in_range) st = LRE_DOM_MATCHED;
            }
        }
        lre_dom_words_put(d, out, st);
        lre_dom_words_put(d, out, k);
        lre_dom_words_put(d, out, pos);
    }
    return !d->oom;
}

/* Whether the String the state at `s` was reached by is a witness: as a whole value, or, for an open tail, as
   a head every member that must hold already holds on, whatever follows. */
static bool lre_dom_accepting(LREDomain *d, const uint32_t *s)
{
    uint32_t nread = s[0], prev = s[1];
    size_t at = LRE_DOM_HEAD;

    if (d->pay && s[2] < LRE_DOM_PAY_END) return false;
    if (d->lead != LRE_DOMAIN_NO_LEAD && nread == 1 && !d->open_tail) return false;   /* the lead alone reads "" */
    if (d->lead != LRE_DOMAIN_NO_LEAD && nread == 0 && d->open_tail) return false;
    if (d->nonempty && !d->open_tail && nread == 0) return false;
    for (int i = 0; i < d->nprog; i++) {
        const LREDomProg *p = &d->prog[i];
        uint32_t st = s[at], n = s[at + 1];
        bool m = st == LRE_DOM_MATCHED;

        if (st == LRE_DOM_LIVE)
            m = lre_dom_closure(d, p, s + at + 2, n, nread == 0, prev,
                                d->open_tail ? LRE_DOM_NEXT_ANY : LRE_DOM_NEXT_END, false, s[2] == LRE_DOM_PAY_END);
        at += 2 + (size_t)n * (size_t)(1 + p->nreg);
        if (p->want ? !m : (m || d->oom)) return false;
    }
    for (int i = 0; i < d->ntok; i++, at += 3)
        if (d->tok[i].holds && s[at] != LRE_DOM_MATCHED) return false;
    return !d->oom;
}

/* ---- The search ----------------------------------------------------------------------------------------- */

static uint64_t lre_dom_hash(const uint32_t *w, size_t n)
{
    uint64_t h = 1469598103934665603ull;

    for (size_t i = 0; i < n; i++) h = (h ^ w[i]) * 1099511628211ull;
    return h;
}

/* Adds the state `s` reached from node `parent` by unit `unit` unless it is already a node; answers its node
   index, or UINT32_MAX where it was known. */
static uint32_t lre_dom_node(LREDomain *d, const LREDomWords *s, uint32_t parent, uint32_t unit)
{
    uint64_t h = lre_dom_hash(s->w, s->n);
    uint32_t i;
    LREDomNode *nd;

    d->work += s->n;

    if (2 * (d->nnode + 1) > d->hash_cap) {
        uint32_t nc = d->hash_cap ? 2 * d->hash_cap : 256, *nh = calloc(nc, sizeof *nh);

        if (!nh) { d->oom = true; return UINT32_MAX; }
        for (uint32_t j = 0; j < d->nnode; j++) {
            const LREDomNode *o = &d->node[j];
            uint32_t k = (uint32_t)lre_dom_hash((const uint32_t *)(d->arena + o->off), o->len) & (nc - 1);

            d->work += o->len;

            while (nh[k]) k = (k + 1) & (nc - 1);
            nh[k] = j + 1;
        }
        free(d->hash);
        d->hash = nh;
        d->hash_cap = nc;
    }
    for (i = (uint32_t)h & (d->hash_cap - 1); d->hash[i]; i = (i + 1) & (d->hash_cap - 1)) {
        const LREDomNode *o = &d->node[d->hash[i] - 1];

        d->work += o->len == s->n ? s->n : 1;
        if (o->len == s->n && !memcmp(d->arena + o->off, s->w, s->n * sizeof *s->w)) return UINT32_MAX;
    }
    {
        size_t ncap = d->node_cap, need = s->n * sizeof *s->w;

        d->node = lre_dom_grow(d, d->node, &ncap, (size_t)d->nnode + 1, sizeof *d->node);
        d->node_cap = (uint32_t)ncap;
        d->arena = lre_dom_grow(d, d->arena, &d->arena_cap, d->arena_len + need, 1);
        if (d->oom) return UINT32_MAX;
        memcpy(d->arena + d->arena_len, s->w, need);
    }
    nd = &d->node[d->nnode];
    nd->parent = parent;
    nd->unit = unit;
    nd->off = (uint32_t)d->arena_len;
    nd->len = (uint32_t)s->n;
    d->arena_len += s->n * sizeof *s->w;
    d->hash[i] = d->nnode + 1;
    return d->nnode++;
}

/* The units two candidates are told apart by: each reading opcode of each program, line termination, word
   membership, equality with each token unit and with the lead. */
static bool lre_dom_same_class(LREDomain *d, uint32_t a, uint32_t b)
{
    if (is_line_terminator(a) != is_line_terminator(b) || lre_dom_is_word(a, true) != lre_dom_is_word(b, true) ||
        (a == d->lead) != (b == d->lead))
        return false;
    for (int i = 0; i < d->nprog; i++) {
        const LREDomProg *p = &d->prog[i];

        d->work += (uint64_t)p->body_len;
        for (int pos = 0; pos < p->body_len; pos += re_ins_len(p->body, pos))
            if (lre_dom_is_reader(p->body[pos]) &&
                lre_dom_reads(p, p->body + pos, a) != lre_dom_reads(p, p->body + pos, b))
                return false;
    }
    for (int i = 0; i < d->ntok; i++) {
        d->work += (uint64_t)d->tok[i].n;
        for (int k = 0; k < d->tok[i].n; k++)
            if ((d->tok[i].u[k] == a) != (d->tok[i].u[k] == b)) return false;
    }
    return true;
}

int lre_domain_set_alphabet(LREDomain *d, const uint32_t *units, int n)
{
    DCHECK(d->found < 0 && d->nnode == 0 && !d->alpha, "a string domain's alphabet was set twice or late");
    d->alpha = malloc((size_t)(n ? n : 1) * sizeof *d->alpha);
    d->rep = malloc((size_t)(n ? n : 1) * sizeof *d->rep);
    if (!d->alpha || !d->rep) return LRE_RET_MEMORY_ERROR;
    for (int i = 0; i < n; i++) {
        DCHECK(units[i] < 0xD800 || (units[i] > 0xDFFF && units[i] <= 0xFFFF),
               "a string domain's alphabet holds a surrogate or a unit past the BMP, which one unit cannot spell");
        d->alpha[d->nalpha++] = units[i];
    }
    return 0;
}

/* The class representatives of the alphabet, in its preference order: the search's first work. */
static void lre_dom_classes(LREDomain *d)
{
    for (int i = 0; i < d->nalpha; i++) {
        int k;

        for (k = 0; k < d->nrep && !lre_dom_same_class(d, d->rep[k], d->alpha[i]); k++) {}
        if (k == d->nrep) d->rep[d->nrep++] = d->alpha[i];
    }
    d->classed = true;
}

/* The state after reading the whole payload from the node at `at`, into `out`; false where a member refuses it. */
static bool lre_dom_advance_payload(LREDomain *d, uint32_t at, LREDomWords *out)
{
    LREDomWords in = { 0 };
    bool ok = true;

    for (int k = 0; ok && k < d->npay; k++) {
        const uint32_t *from = k ? in.w : (const uint32_t *)(d->arena + d->node[at].off);

        ok = lre_dom_advance(d, from, d->pay[k], k + 1 < d->npay ? LRE_DOM_PAY_IN : LRE_DOM_PAY_END, out);
        if (ok && k + 1 < d->npay) { LREDomWords t = in; in = *out; *out = t; }
    }
    free(in.w);
    return ok && !d->oom;
}

/* Expands the next node: the payload where it is ahead, then one child per class representative (only the lead first
   where there is one). */
static int lre_dom_expand(LREDomain *d)
{
    LREDomWords out = { 0 };
    uint32_t at = d->head++;
    bool lead_first = ((const uint32_t *)(d->arena + d->node[at].off))[0] == 0 && d->lead != LRE_DOMAIN_NO_LEAD;
    const uint32_t pay = ((const uint32_t *)(d->arena + d->node[at].off))[2];
    int r = 0;

    for (int i = d->pay && pay == LRE_DOM_PAY_AHEAD && !lead_first ? -1 : 0; i < (lead_first ? 1 : d->nrep); i++) {
        uint32_t c = i < 0 ? LRE_DOMAIN_PAYLOAD : lead_first ? d->lead : d->rep[i], k;
        const uint32_t *in = (const uint32_t *)(d->arena + d->node[at].off);   /* re-read: the arena moves */

        if (i < 0 ? !lre_dom_advance_payload(d, at, &out)
                  : !lre_dom_advance(d, in, c, pay == LRE_DOM_PAY_END ? LRE_DOM_PAY_PAST : pay, &out)) { if (d->oom) { r = LRE_RET_MEMORY_ERROR; break; } continue; }
        k = lre_dom_node(d, &out, at, c);
        if (d->oom) { r = LRE_RET_MEMORY_ERROR; break; }
        if (k != UINT32_MAX && lre_dom_accepting(d, (const uint32_t *)(d->arena + d->node[k].off))) {
            d->found = 1;
            d->found_at = k;
            break;
        }
        if (d->oom) { r = LRE_RET_MEMORY_ERROR; break; }
    }
    free(out.w);
    return r;
}

int lre_domain_step(LREDomain *d)
{
    DCHECK(d->alpha != NULL, "a string domain's search began with no alphabet");
    if (!d->classed) {
        lre_dom_classes(d);
        return LRE_RET_YIELD;
    }
    if (d->found < 0 && d->nnode == 0) {
        LREDomWords root = { 0 };

        lre_dom_root(d, &root);
        if (!d->oom) lre_dom_node(d, &root, UINT32_MAX, LRE_DOM_NO_UNIT);
        free(root.w);
        if (d->oom) return LRE_RET_MEMORY_ERROR;
        if (lre_dom_accepting(d, (const uint32_t *)d->arena)) { d->found = 1; d->found_at = 0; }
        if (d->oom) return LRE_RET_MEMORY_ERROR;
        if (d->found < 0) return LRE_RET_YIELD;
    }
    if (d->found < 0) {
        int r;

        if (d->head == d->nnode) d->found = 0;
        else if ((r = lre_dom_expand(d)) < 0) return r;
        else if (d->found < 0) return LRE_RET_YIELD;
    }
    if (d->found == 1 && !d->wit) {
        int n = 0;

        for (uint32_t k = d->found_at; k != 0; k = d->node[k].parent) n++;
        d->wit = malloc((size_t)(n ? n : 1) * sizeof *d->wit);
        if (!d->wit) return LRE_RET_MEMORY_ERROR;
        d->nwit = n;
        for (uint32_t k = d->found_at; k != 0; k = d->node[k].parent) d->wit[--n] = d->node[k].unit;
    }
    return d->found;
}

int lre_domain_witness(const LREDomain *d, const uint32_t **units)
{
    DCHECK(d->found == 1, "a string domain's witness was asked of a search that found none");
    *units = d->wit;
    return d->nwit;
}

int lre_domain_check_begin(LREDomain *d, const uint32_t *units, int n)
{
    LREDomWords s = { 0 };

    DCHECK(!d->chk_u && n >= 0 && !d->pay, "a string domain's check began over another, over a negative length, or over "
                                           "a value whose payload it cannot tell");
    d->chk_u = malloc((size_t)(n ? n : 1) * sizeof *d->chk_u);
    if (!d->chk_u) return LRE_RET_MEMORY_ERROR;
    memcpy(d->chk_u, units, (size_t)n * sizeof *units);
    d->chk_n = (uint32_t)n;
    d->chk_at = 0;
    lre_dom_root(d, &s);
    d->chk_w = s.w;
    d->chk_wn = s.n;
    d->chk_wcap = s.cap;
    return d->oom ? LRE_RET_MEMORY_ERROR : 0;
}

/* The check's end: its answer, and its state given back. */
static int lre_dom_check_end(LREDomain *d, int ok)
{
    free(d->chk_u); free(d->chk_w);
    d->chk_u = d->chk_w = NULL;
    d->chk_n = d->chk_at = 0;
    d->chk_wn = d->chk_wcap = 0;
    return d->oom ? LRE_RET_MEMORY_ERROR : ok;
}

int lre_domain_check_step(LREDomain *d)
{
    LREDomWords in, out = { 0 };
    bool ok;

    DCHECK(d->chk_u != NULL, "a string domain's check was stepped with none begun");
    if (d->chk_at == d->chk_n) return lre_dom_check_end(d, lre_dom_accepting(d, d->chk_w));
    in = (LREDomWords){ d->chk_w, d->chk_wn, d->chk_wcap };
    ok = lre_dom_advance(d, in.w, d->chk_u[d->chk_at++], LRE_DOM_PAY_AHEAD, &out);
    free(in.w);
    d->chk_w = out.w;
    d->chk_wn = out.n;
    d->chk_wcap = out.cap;
    if (!ok || d->oom) return lre_dom_check_end(d, 0);
    return LRE_RET_YIELD;
}

uint64_t lre_domain_work(const LREDomain *d)
{
    return d->work;
}

size_t lre_domain_bytes(const LREDomain *d)
{
    size_t n = sizeof *d + (size_t)d->nprog * sizeof *d->prog + (size_t)d->ntok * sizeof *d->tok;

    for (int i = 0; i < d->nprog; i++) n += (size_t)RE_HEADER_LEN + (size_t)d->prog[i].body_len;
    for (int i = 0; i < d->ntok; i++) n += (size_t)d->tok[i].n * (sizeof *d->tok[i].u + sizeof *d->tok[i].fail);
    n += ((size_t)d->chk_n + d->chk_wcap + (size_t)d->npay) * sizeof(uint32_t);
    return n + (size_t)d->nalpha * 2 * sizeof *d->alpha + d->arena_cap + (size_t)d->node_cap * sizeof *d->node +
           (size_t)d->hash_cap * sizeof *d->hash + (size_t)d->nwit * sizeof *d->wit +
           (d->cbuf_cap + d->rbuf_cap) * sizeof *d->cbuf + (size_t)d->vset_cap * sizeof *d->vset;
}

/* ---- The state as bytes ----------------------------------------------------------------------------------
   Every field a step reads, little-endian: the members, the alphabet and its classes, the search's arena, nodes,
   head and hash, its outcome and its work. A closure's scratch is no state: each closure clears it first. */

typedef struct { uint8_t *b; size_t n, cap; bool oom; } LREDomBuf;

static void lre_dom_put(LREDomBuf *o, const void *p, size_t n)
{
    if (o->oom) return;
    if (o->n + n > o->cap) {
        size_t nc = o->cap ? o->cap : 256;
        uint8_t *q;

        while (nc < o->n + n) nc *= 2;
        if (!(q = realloc(o->b, nc))) { o->oom = true; return; }
        o->b = q;
        o->cap = nc;
    }
    memcpy(o->b + o->n, p, n);
    o->n += n;
}

static void lre_dom_put32(LREDomBuf *o, uint32_t v)
{
    uint8_t b[4] = { (uint8_t)v, (uint8_t)(v >> 8), (uint8_t)(v >> 16), (uint8_t)(v >> 24) };

    lre_dom_put(o, b, 4);
}

static void lre_dom_put64(LREDomBuf *o, uint64_t v)
{
    lre_dom_put32(o, (uint32_t)v);
    lre_dom_put32(o, (uint32_t)(v >> 32));
}

static void lre_dom_put32s(LREDomBuf *o, const uint32_t *v, size_t n)
{
    for (size_t i = 0; i < n; i++) lre_dom_put32(o, v[i]);
}

int lre_domain_write(const LREDomain *d, uint8_t **buf, size_t *len)
{
    LREDomBuf o = { *buf, *len, *len, false };

    DCHECK(!d->oom, "a string domain that ran out of memory was written as a state a resume could continue");
    lre_dom_put32(&o, 0x4D4F444Cu);   /* "LDOM" */
    lre_dom_put32(&o, d->lead);
    lre_dom_put32(&o, d->open_tail | (uint32_t)d->classed << 1 | (uint32_t)d->nonempty << 2);
    lre_dom_put32(&o, (uint32_t)d->nprog);
    for (int i = 0; i < d->nprog; i++) {
        const LREDomProg *p = &d->prog[i];

        lre_dom_put32(&o, (uint32_t)(RE_HEADER_LEN + p->body_len));
        lre_dom_put(&o, p->bc, (size_t)(RE_HEADER_LEN + p->body_len));
        lre_dom_put32(&o, p->want);
    }
    lre_dom_put32(&o, (uint32_t)d->ntok);
    for (int i = 0; i < d->ntok; i++) {
        const LREDomTok *t = &d->tok[i];

        lre_dom_put32(&o, (uint32_t)t->n);
        lre_dom_put32s(&o, t->u, (size_t)t->n);
        lre_dom_put32(&o, t->holds | (uint32_t)t->last << 1);
        lre_dom_put32(&o, t->start);
        lre_dom_put32(&o, t->lo);
        lre_dom_put32(&o, t->hi);
    }
    lre_dom_put32(&o, (uint32_t)d->npay);
    if (d->pay) {
        int prog = d->nprog - 1;

        while (prog >= 0 && d->prog[prog].cap < 0) prog--;
        lre_dom_put32s(&o, d->pay, (size_t)d->npay);
        lre_dom_put32(&o, (uint32_t)prog);
        lre_dom_put32(&o, prog < 0 ? 0 : (uint32_t)d->prog[prog].cap);
    }
    lre_dom_put32(&o, (uint32_t)d->nalpha);
    lre_dom_put32s(&o, d->alpha, (size_t)d->nalpha);
    lre_dom_put32(&o, (uint32_t)d->nrep);
    lre_dom_put32s(&o, d->rep, (size_t)d->nrep);
    lre_dom_put32(&o, (uint32_t)(d->arena_len / sizeof(uint32_t)));
    lre_dom_put32s(&o, (const uint32_t *)d->arena, d->arena_len / sizeof(uint32_t));
    lre_dom_put32(&o, d->nnode);
    for (uint32_t i = 0; i < d->nnode; i++) {
        lre_dom_put32(&o, d->node[i].parent);
        lre_dom_put32(&o, d->node[i].unit);
        lre_dom_put32(&o, d->node[i].off);
        lre_dom_put32(&o, d->node[i].len);
    }
    lre_dom_put32(&o, d->head);
    lre_dom_put32(&o, d->hash_cap);
    lre_dom_put32s(&o, d->hash, d->hash_cap);
    lre_dom_put32(&o, (uint32_t)d->found);
    lre_dom_put32(&o, d->found_at);
    lre_dom_put32(&o, d->wit ? (uint32_t)d->nwit : UINT32_MAX);
    if (d->wit) lre_dom_put32s(&o, d->wit, (size_t)d->nwit);
    lre_dom_put32(&o, d->chk_u ? d->chk_n : UINT32_MAX);
    if (d->chk_u) {
        lre_dom_put32s(&o, d->chk_u, d->chk_n);
        lre_dom_put32(&o, d->chk_at);
        lre_dom_put32(&o, (uint32_t)d->chk_wn);
        lre_dom_put32s(&o, d->chk_w, d->chk_wn);
    }
    lre_dom_put64(&o, d->work);
    *buf = o.b;
    *len = o.n;
    return o.oom ? LRE_RET_MEMORY_ERROR : 0;
}

typedef struct { const uint8_t *p, *end; bool bad; } LREDomIn;

static uint32_t lre_dom_get32(LREDomIn *in)
{
    uint32_t v;

    if (in->bad || in->end - in->p < 4) { in->bad = true; return 0; }
    v = (uint32_t)in->p[0] | (uint32_t)in->p[1] << 8 | (uint32_t)in->p[2] << 16 | (uint32_t)in->p[3] << 24;
    in->p += 4;
    return v;
}

/* `n` words into a fresh array (at least one element, so a zero count still owns a block); NULL on a short read
   or an allocation failure, which the caller tells apart by `in->bad`. */
static uint32_t *lre_dom_get32s(LREDomIn *in, uint32_t n)
{
    uint32_t *v;

    if (in->bad || (size_t)(in->end - in->p) / 4 < n) { in->bad = true; return NULL; }
    if (!(v = malloc((size_t)(n ? n : 1) * sizeof *v))) return NULL;
    for (uint32_t i = 0; i < n; i++) v[i] = lre_dom_get32(in);
    return v;
}

LREDomain *lre_domain_read(const uint8_t **p, const uint8_t *end, int *err)
{
    LREDomIn in = { *p, end, false };
    LREDomain *d;
    uint32_t flags, n, nw;

    *err = 0;
    if (lre_dom_get32(&in) != 0x4D4F444Cu) { *err = -1; return NULL; }
    if (!(d = lre_domain_new(lre_dom_get32(&in), false))) { *err = LRE_RET_MEMORY_ERROR; return NULL; }
    flags = lre_dom_get32(&in);
    d->open_tail = (flags & 1) != 0;
    d->classed = (flags & 2) != 0;
    d->nonempty = (flags & 4) != 0;
    n = lre_dom_get32(&in);
    for (uint32_t i = 0; i < n && !in.bad && !*err; i++) {
        uint32_t bl = lre_dom_get32(&in), want;
        const uint8_t *bc = in.p;
        int r;

        if (in.bad || (size_t)(in.end - in.p) < bl || bl < RE_HEADER_LEN || lre_check_bytecode(bc, (int)bl) != 0) {
            in.bad = true;
            break;
        }
        in.p += bl;
        want = lre_dom_get32(&in);
        if (in.bad) break;
        /* A written domain holds only programs it admitted. */
        if ((r = lre_domain_add_program(d, bc, (int)bl, want != 0)) == 0) in.bad = true;
        else if (r < 0) *err = LRE_RET_MEMORY_ERROR;
    }
    n = lre_dom_get32(&in);
    for (uint32_t i = 0; i < n && !in.bad && !*err; i++) {
        uint32_t tn = lre_dom_get32(&in), *u = tn ? lre_dom_get32s(&in, tn) : NULL, tf, start, lo, hi;

        if (!tn) in.bad = true;
        if (in.bad) { free(u); break; }
        if (!u) { *err = LRE_RET_MEMORY_ERROR; break; }
        tf = lre_dom_get32(&in);
        start = lre_dom_get32(&in);
        lo = lre_dom_get32(&in);
        hi = lre_dom_get32(&in);
        if (!in.bad && (lo > hi || ((tf & 1) && ((tf & 2) ? hi > start : lo < start)))) in.bad = true;
        if (!in.bad && lre_domain_add_token(d, u, (int)tn, (tf & 1) != 0, (tf & 2) != 0, start, lo, hi) != 1)
            *err = LRE_RET_MEMORY_ERROR;
        free(u);
    }
    if (!in.bad && !*err && (n = lre_dom_get32(&in)) != 0) {
        uint32_t *u = lre_dom_get32s(&in, n);
        int prog = (int)lre_dom_get32(&in), cap = (int)lre_dom_get32(&in);

        if (!u && !in.bad) *err = LRE_RET_MEMORY_ERROR;
        if (d->open_tail || prog < -1 || prog >= d->nprog || cap < 0 || n > INT32_MAX) in.bad = true;
        if (!in.bad && !*err && lre_domain_set_payload(d, u, (int)n, prog, cap) < 0) *err = LRE_RET_MEMORY_ERROR;
        free(u);
    }
    if (!in.bad && !*err) {
        n = lre_dom_get32(&in);
        if (!(d->alpha = lre_dom_get32s(&in, n)) && !in.bad) *err = LRE_RET_MEMORY_ERROR;
        d->nalpha = (int)n;
        n = lre_dom_get32(&in);
        if (!in.bad && !*err && n > (uint32_t)d->nalpha) in.bad = true;
        /* Sized for the alphabet, as lre_domain_set_alphabet sizes it; only the first `nrep` were written. */
        if (!in.bad && !*err && !(d->rep = malloc((size_t)(d->nalpha ? d->nalpha : 1) * sizeof *d->rep)))
            *err = LRE_RET_MEMORY_ERROR;
        if ((size_t)(in.end - in.p) / 4 < n) in.bad = true;
        for (uint32_t i = 0; !in.bad && !*err && i < n; i++) d->rep[i] = lre_dom_get32(&in);
        d->nrep = (int)n;
    }
    if (!in.bad && !*err) {
        uint32_t *a;

        nw = lre_dom_get32(&in);
        if ((a = lre_dom_get32s(&in, nw))) {
            d->arena = (uint8_t *)a;
            d->arena_len = d->arena_cap = (size_t)nw * sizeof(uint32_t);
            if (!nw) d->arena_cap = sizeof(uint32_t);
        } else if (!in.bad) *err = LRE_RET_MEMORY_ERROR;
    }
    if (!in.bad && !*err) {
        n = lre_dom_get32(&in);
        if ((size_t)(in.end - in.p) / 16 < n) in.bad = true;
        else if (!(d->node = malloc((size_t)(n ? n : 1) * sizeof *d->node))) *err = LRE_RET_MEMORY_ERROR;
        for (uint32_t i = 0; i < n && !in.bad && !*err; i++) {
            LREDomNode *nd = &d->node[i];

            nd->parent = lre_dom_get32(&in);
            nd->unit = lre_dom_get32(&in);
            nd->off = lre_dom_get32(&in);
            nd->len = lre_dom_get32(&in);
            if ((size_t)nd->off + (size_t)nd->len * sizeof(uint32_t) > d->arena_len ||
                (i > 0 && nd->parent >= i) || (i == 0 && nd->parent != UINT32_MAX))
                in.bad = true;
        }
        if (d->node) { d->nnode = n; d->node_cap = n ? n : 1; }
    }
    if (!in.bad && !*err) {
        d->head = lre_dom_get32(&in);
        d->hash_cap = lre_dom_get32(&in);
        if (d->head > d->nnode || (d->hash_cap & (d->hash_cap - 1)) || (d->nnode && 2 * d->nnode > d->hash_cap))
            in.bad = true;
        else if (!(d->hash = lre_dom_get32s(&in, d->hash_cap)) && !in.bad) *err = LRE_RET_MEMORY_ERROR;
        for (uint32_t i = 0; d->hash && i < d->hash_cap && !in.bad; i++)
            if (d->hash[i] > d->nnode) in.bad = true;
        if (!d->hash_cap) { free(d->hash); d->hash = NULL; }
    }
    if (!in.bad && !*err) {
        d->found = (int)lre_dom_get32(&in);
        d->found_at = lre_dom_get32(&in);
        nw = lre_dom_get32(&in);
        if (d->found < -1 || d->found > 1 || (d->found == 1 && d->found_at >= d->nnode)) in.bad = true;
        if (!in.bad && nw != UINT32_MAX) {
            if (!(d->wit = lre_dom_get32s(&in, nw)) && !in.bad) *err = LRE_RET_MEMORY_ERROR;
            d->nwit = (int)nw;
        }
        nw = lre_dom_get32(&in);
        if (!in.bad && nw != UINT32_MAX) {
            uint32_t at, wn;

            if (!(d->chk_u = lre_dom_get32s(&in, nw)) && !in.bad) *err = LRE_RET_MEMORY_ERROR;
            d->chk_n = nw;
            at = lre_dom_get32(&in);
            wn = lre_dom_get32(&in);
            if (!in.bad && at > nw) in.bad = true;
            d->chk_at = at;
            if (!in.bad && !*err && !(d->chk_w = lre_dom_get32s(&in, wn)) && !in.bad) *err = LRE_RET_MEMORY_ERROR;
            d->chk_wcap = wn ? wn : 1;
            d->chk_wn = wn;
        }
        d->work = (uint64_t)lre_dom_get32(&in);
        d->work |= (uint64_t)lre_dom_get32(&in) << 32;
    }
    if (in.bad || *err) {
        if (!*err) *err = -1;
        lre_domain_free(d);
        return NULL;
    }
    *p = in.p;
    return d;
}
