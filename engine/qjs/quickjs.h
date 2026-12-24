/*
 * QuickJS Javascript Engine
 *
 * Copyright (c) 2017-2026 Fabrice Bellard
 * Copyright (c) 2017-2024 Charlie Gordon
 * Copyright (c) 2023-2026 Ben Noordhuis
 * Copyright (c) 2023-2026 Saúl Ibarra Corretgé
 *
 * Permission is hereby granted, free of charge, to any person obtaining a copy
 * of this software and associated documentation files (the "Software"), to deal
 * in the Software without restriction, including without limitation the rights
 * to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
 * copies of the Software, and to permit persons to whom the Software is
 * furnished to do so, subject to the following conditions:
 *
 * The above copyright notice and this permission notice shall be included in
 * all copies or substantial portions of the Software.
 *
 * THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
 * IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
 * FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL
 * THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
 * LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
 * OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
 * THE SOFTWARE.
 */
#ifndef QUICKJS_H
#define QUICKJS_H

#include <stdbool.h>
#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include <math.h>

#ifdef __cplusplus
extern "C" {
#endif

#define QUICKJS_NG 1

/* Helpers. */
#if defined(_WIN32) || defined(__CYGWIN__)
# define QUICKJS_NG_PLAT_WIN32 1
#endif /* defined(_WIN32) || defined(__CYGWIN__) */

#if defined(__GNUC__) || defined(__clang__)
# define QUICKJS_NG_CC_GNULIKE 1
#endif /* defined(__GNUC__) || defined(__clang__) */

/*
 * `JS_EXTERN` -- helper macro that must be used to mark the external
 * interfaces of libqjs.
 *
 * Define BUILDING_QJS_SHARED when building and USING_QJS_SHARED when using
 * shared libqjs.
 *
 * Windows note: The `__declspec` syntax is supported by both Clang and GCC.
 * If building qjs, the BUILDING_QJS_SHARED macro must be defined for libqjs
 * (and only for it) to properly export symbols.
 */
#ifdef QUICKJS_NG_PLAT_WIN32
# if defined(BUILDING_QJS_SHARED)
#  define JS_EXTERN __declspec(dllexport)
# elif defined(USING_QJS_SHARED)
#  define JS_EXTERN __declspec(dllimport)
# else
#  define JS_EXTERN /* nothing */
# endif
#else
# if defined(BUILDING_QJS_SHARED) && defined(QUICKJS_NG_CC_GNULIKE)
#  define JS_EXTERN __attribute__((visibility("default")))
# else
#  define JS_EXTERN /* nothing */
# endif
#endif /* QUICKJS_NG_PLAT_WIN32 */

/*
 * `JS_LIBC_EXTERN` -- helper macro that must be used to mark the extern
 * interfaces of quickjs-libc specifically.
 */
#if defined(QUICKJS_NG_BUILD) && !defined(QJS_BUILD_LIBC) && defined(QUICKJS_NG_PLAT_WIN32)
/*
 * We are building QuickJS-NG, quickjs-libc is a static library and we are on
 * Windows. Then, make sure to not export any interfaces.
 */
# define JS_LIBC_EXTERN /* nothing */
#else
/*
 * Otherwise, if we are either (1) not building QuickJS-NG, (2) libc is built as
 * a part of libqjs, or (3) we are not on Windows, define JS_LIBC_EXTERN to
 * JS_EXTERN.
 */
# define JS_LIBC_EXTERN JS_EXTERN
#endif

/*
 * `JS_MODULE_EXTERN` -- helper macro that must be used to mark `js_init_module`
 * and other public functions of the binary modules. See examples/ for examples
 * of the usage.
 *
 * Windows note: -DQUICKJS_NG_MODULE_BUILD must be set when building a binary
 * module to properly set __declspec.
 */
#ifdef QUICKJS_NG_PLAT_WIN32
# ifdef QUICKJS_NG_MODULE_BUILD
#  define JS_MODULE_EXTERN __declspec(dllexport)
# else
#  define JS_MODULE_EXTERN __declspec(dllimport)
# endif
#else
# if defined(QUICKJS_NG_MODULE_BUILD) && defined(QUICKJS_NG_CC_GNULIKE)
#  define JS_MODULE_EXTERN __attribute__((visibility("default")))
# else
#  define JS_MODULE_EXTERN /* nothing */
# endif
#endif /* QUICKJS_NG_PLAT_WIN32 */

/* Borrowed from Folly */
#ifndef JS_PRINTF_FORMAT
/* Clang on Windows doesn't seem to support _Printf_format_string_ */
#if defined(_MSC_VER) && !defined(__clang__)
#include <sal.h>
#define JS_PRINTF_FORMAT _Printf_format_string_
#define JS_PRINTF_FORMAT_ATTR(format_param, dots_param)
#else
#define JS_PRINTF_FORMAT
#if !defined(__clang__) && defined(__GNUC__)
#define JS_PRINTF_FORMAT_ATTR(format_param, dots_param) \
  __attribute__((format(gnu_printf, format_param, dots_param)))
#else
#define JS_PRINTF_FORMAT_ATTR(format_param, dots_param) \
  __attribute__((format(printf, format_param, dots_param)))
#endif
#endif
#endif

/*
 * `JS_CALL_X` -- macro tree for calling a function with a variable number of arguments.
 * This is used for bulk operations such as freeing values or atoms.
 */
#define JS_COUNT_ARGS_(_0, _8, _7, _6, _5, _4, _3, _2, _1, N, ...) N
#define JS_COUNT_ARGS(...) JS_COUNT_ARGS_(0, __VA_ARGS__, 8, 7, 6, 5, 4, 3, 2, 1, 0)

#define JS_CALLX1(F,X,a)               do { F(X,a); } while (0)
#define JS_CALLX2(F,X,a,b)             do { F(X,a); F(X,b); } while (0)
#define JS_CALLX3(F,X,a,b,c)           do { F(X,a); F(X,b); F(X,c); } while (0)
#define JS_CALLX4(F,X,a,b,c,d)         do { F(X,a); F(X,b); F(X,c); F(X,d); } while (0)
#define JS_CALLX5(F,X,a,b,c,d,e)       do { F(X,a); F(X,b); F(X,c); F(X,d); F(X,e); } while (0)
#define JS_CALLX6(F,X,a,b,c,d,e,f)     do { F(X,a); F(X,b); F(X,c); F(X,d); F(X,e); F(X,f); } while (0)
#define JS_CALLX7(F,X,a,b,c,d,e,f,g)   do { F(X,a); F(X,b); F(X,c); F(X,d); F(X,e); F(X,f); F(X,g); } while (0)
#define JS_CALLX8(F,X,a,b,c,d,e,f,g,h) do { F(X,a); F(X,b); F(X,c); F(X,d); F(X,e); F(X,f); F(X,g); F(X,h); } while (0)

#define JS_CALLX__(F, X, N, ...) JS_CALLX##N(F, X, __VA_ARGS__)
#define JS_CALLX_(F, X, N, ...) JS_CALLX__(F, X, N, __VA_ARGS__)

#undef QUICKJS_NG_CC_GNULIKE
#undef QUICKJS_NG_PLAT_WIN32

typedef struct JSRuntime JSRuntime;
typedef struct JSContext JSContext;
typedef struct JSObject JSObject;
typedef struct JSClass JSClass;
typedef uint32_t JSClassID;
typedef uint32_t JSAtom;

/* THE BUILT-IN CLASSES, IN THE SAME ID SPACE A HOST REGISTERS ITS OWN INTO. They are declared here rather than
   inside quickjs.c because JS_GetClassProto and JS_GetClassCtor are the public way to reach a realm's
   intrinsics, and a host that cannot NAME %DataView% cannot ask either of them for it — which left a browser
   component reproducing an intrinsic constructor in C rather than constructing it. The comment beside an entry
   is which arm of JSObject's union that class uses; that is the engine's own note and is why these are one
   list rather than a second copy of the interesting few. */
enum {
    /* classid tag        */    /* union usage   | properties */
    JS_CLASS_OBJECT = 1,        /* must be first */
    JS_CLASS_ARRAY,             /* u.array       | length */
    JS_CLASS_ERROR,
    JS_CLASS_NUMBER,            /* u.object_data */
    JS_CLASS_STRING,            /* u.object_data */
    JS_CLASS_BOOLEAN,           /* u.object_data */
    JS_CLASS_SYMBOL,            /* u.object_data */
    JS_CLASS_ARGUMENTS,         /* u.array       | length */
    JS_CLASS_MAPPED_ARGUMENTS,  /*               | length */
    JS_CLASS_DATE,              /* u.object_data */
    JS_CLASS_MODULE_NS,
    JS_CLASS_C_FUNCTION,        /* u.cfunc */
    JS_CLASS_BYTECODE_FUNCTION, /* u.func */
    JS_CLASS_BOUND_FUNCTION,    /* u.bound_function */
    JS_CLASS_C_FUNCTION_DATA,   /* u.c_function_data_record */
    JS_CLASS_C_CLOSURE,         /* u.c_closure_record */
    JS_CLASS_GENERATOR_FUNCTION, /* u.func */
    JS_CLASS_FOR_IN_ITERATOR,   /* u.for_in_iterator */
    JS_CLASS_REGEXP,            /* u.regexp */
    JS_CLASS_ARRAY_BUFFER,      /* u.array_buffer */
    JS_CLASS_SHARED_ARRAY_BUFFER, /* u.array_buffer */
    JS_CLASS_UINT8C_ARRAY,      /* u.array (typed_array) */
    JS_CLASS_INT8_ARRAY,        /* u.array (typed_array) */
    JS_CLASS_UINT8_ARRAY,       /* u.array (typed_array) */
    JS_CLASS_INT16_ARRAY,       /* u.array (typed_array) */
    JS_CLASS_UINT16_ARRAY,      /* u.array (typed_array) */
    JS_CLASS_INT32_ARRAY,       /* u.array (typed_array) */
    JS_CLASS_UINT32_ARRAY,      /* u.array (typed_array) */
    JS_CLASS_BIG_INT64_ARRAY,   /* u.array (typed_array) */
    JS_CLASS_BIG_UINT64_ARRAY,  /* u.array (typed_array) */
    JS_CLASS_FLOAT16_ARRAY,     /* u.array (typed_array) */
    JS_CLASS_FLOAT32_ARRAY,     /* u.array (typed_array) */
    JS_CLASS_FLOAT64_ARRAY,     /* u.array (typed_array) */
    JS_CLASS_DATAVIEW,          /* u.typed_array */
    JS_CLASS_BIG_INT,           /* u.object_data */
    JS_CLASS_MAP,               /* u.map_state */
    JS_CLASS_SET,               /* u.map_state */
    JS_CLASS_WEAKMAP,           /* u.map_state */
    JS_CLASS_WEAKSET,           /* u.map_state */
    JS_CLASS_ITERATOR,
    JS_CLASS_ITERATOR_CONCAT,   /* u.iterator_concat_data */
    JS_CLASS_ITERATOR_ZIP,      /* u.iterator_zip_data */
    JS_CLASS_ITERATOR_HELPER,   /* u.iterator_helper_data */
    JS_CLASS_ITERATOR_WRAP,     /* u.iterator_wrap_data */
    JS_CLASS_MAP_ITERATOR,      /* u.map_iterator_data */
    JS_CLASS_SET_ITERATOR,      /* u.map_iterator_data */
    JS_CLASS_ARRAY_ITERATOR,    /* u.array_iterator_data */
    JS_CLASS_STRING_ITERATOR,   /* u.array_iterator_data */
    JS_CLASS_REGEXP_STRING_ITERATOR,   /* u.regexp_string_iterator_data */
    JS_CLASS_GENERATOR,         /* u.generator_data */
    JS_CLASS_DISPOSABLE_STACK,
    JS_CLASS_PROXY,             /* u.proxy_data */
    JS_CLASS_PROMISE,           /* u.promise_data */
    JS_CLASS_PROMISE_RESOLVE_FUNCTION,  /* u.promise_function_data */
    JS_CLASS_PROMISE_REJECT_FUNCTION,   /* u.promise_function_data */
    JS_CLASS_ASYNC_FUNCTION,            /* u.func */
    JS_CLASS_ASYNC_FUNCTION_RESOLVE,    /* u.async_function_data */
    JS_CLASS_ASYNC_FUNCTION_REJECT,     /* u.async_function_data */
    JS_CLASS_ASYNC_FROM_SYNC_ITERATOR,  /* u.async_from_sync_iterator_data */
    JS_CLASS_ASYNC_GENERATOR_FUNCTION,  /* u.func */
    JS_CLASS_ASYNC_GENERATOR,   /* u.async_generator_data */
    JS_CLASS_ASYNC_DISPOSABLE_STACK,
    JS_CLASS_WEAK_REF,
    JS_CLASS_FINALIZATION_REGISTRY,
    JS_CLASS_DOM_EXCEPTION,
    JS_CLASS_CALL_SITE,
    JS_CLASS_RAWJSON,
    JS_CLASS_SHADOW_REALM,      /* u.shadow_realm_data */
    JS_CLASS_WRAPPED_FUNCTION,  /* u.wrapped_function_data */
    JS_CLASS_CONCOLIC,          /* u.opaque: the solver's record (JS_NewConcolic) */

    JS_CLASS_INIT_COUNT, /* last entry for predefined classes */
};

/* Unless documented otherwise, C string pointers (`char *` or `const char *`)
   are assumed to verify these constraints:
   - unless a length is passed separately, the string has a null terminator
   - string contents is either pure ASCII or is UTF-8 encoded.
 */

/* Overridable purely for testing purposes; don't touch. */
#ifndef JS_NAN_BOXING
#if INTPTR_MAX < INT64_MAX
#define JS_NAN_BOXING 1 /* Use NAN boxing for 32bit builds. */
#endif
#endif

enum {
    /* all tags with a reference count are negative */
    JS_TAG_FIRST       = -9, /* first negative tag */
    JS_TAG_BIG_INT     = -9,
    JS_TAG_SYMBOL      = -8,
    JS_TAG_STRING      = -7,
    JS_TAG_STRING_ROPE = -6,
    /* An unknown (concolic) value: its pointer is a JSObject of JS_CLASS_CONCOLIC, so the interpreter's tag
       dispatch reaches the unknown's own arm instead of an ordinary object's. */
    JS_TAG_CONCOLIC    = -4,
    JS_TAG_MODULE      = -3, /* used internally */
    JS_TAG_FUNCTION_BYTECODE = -2, /* used internally */
    JS_TAG_OBJECT      = -1,

    JS_TAG_INT         = 0,
    JS_TAG_BOOL        = 1,
    JS_TAG_NULL        = 2,
    JS_TAG_UNDEFINED   = 3,
    JS_TAG_UNINITIALIZED = 4,
    JS_TAG_CATCH_OFFSET = 5,
    JS_TAG_EXCEPTION   = 6,
    JS_TAG_SHORT_BIG_INT = 7,
    JS_TAG_FLOAT64     = 8,
    /* any larger tag is FLOAT64 if JS_NAN_BOXING */
};

#if !defined(JS_CHECK_JSVALUE)
#define JSValueConst JSValue
#endif

// JS_CHECK_JSVALUE build mode does not produce working code but is here to
// help catch reference counting bugs at compile time, by making it harder
// to mix up JSValue and JSValueConst
//
// rules:
//
// - a function with a JSValue parameter takes ownership;
//   caller must *not* call JS_FreeValue
//
// - a function with a JSValueConst parameter does not take ownership;
//   caller *must* call JS_FreeValue
//
// - a function returning a JSValue transfers ownership to caller;
//   caller *must* call JS_FreeValue
//
// - a function returning a JSValueConst does *not* transfer ownership;
//   caller must *not* call JS_FreeValue
#if defined(JS_CHECK_JSVALUE)

typedef struct JSValue *JSValue;
typedef const struct JSValue *JSValueConst;

#define JS_MKVAL(tag, val)       ((JSValue)((tag) | (intptr_t)(val) << 4))
#define JS_MKPTR(tag, ptr)       ((JSValue)((tag) | (intptr_t)(ptr)))
#define JS_VALUE_GET_NORM_TAG(v) ((int)((intptr_t)(v) & 15))
#define JS_VALUE_GET_TAG(v)      ((int)((intptr_t)(v) & 15))
#define JS_VALUE_GET_SHORT_BIG_INT(v) JS_VALUE_GET_INT(v)
#define JS_VALUE_GET_PTR(v)      ((void *)((intptr_t)(v) & ~15))
#define JS_VALUE_GET_INT(v)      ((int)((intptr_t)(v) >> 4))
#define JS_VALUE_GET_BOOL(v)     ((int)((intptr_t)(v) >> 4))
#define JS_VALUE_GET_FLOAT64(v)  ((double)((intptr_t)(v) >> 4))
#define JS_TAG_IS_FLOAT64(tag)   ((int)(tag) == JS_TAG_FLOAT64)
#define JS_NAN                   JS_MKVAL(JS_TAG_FLOAT64, 0)

static inline JSValue __JS_NewFloat64(double d)
{
    return JS_MKVAL(JS_TAG_FLOAT64, (int)d);
}

static inline bool JS_VALUE_IS_NAN(JSValue v)
{
    (void)&v;
    return false;
}

#elif defined(JS_NAN_BOXING) && JS_NAN_BOXING

typedef uint64_t JSValue;

#define JS_VALUE_GET_TAG(v) (int)((v) >> 32)
#define JS_VALUE_GET_INT(v) (int)(v)
#define JS_VALUE_GET_BOOL(v) (int)(v)
#define JS_VALUE_GET_SHORT_BIG_INT(v) (int)(v)
#define JS_VALUE_GET_PTR(v) (void *)(intptr_t)(v)

#define JS_MKVAL(tag, val) (((uint64_t)(tag) << 32) | (uint32_t)(val))
#define JS_MKPTR(tag, ptr) (((uint64_t)(tag) << 32) | (uintptr_t)(ptr))

#define JS_FLOAT64_TAG_ADDEND (0x7ff80000 - JS_TAG_FIRST + 1) /* quiet NaN encoding */

static inline double JS_VALUE_GET_FLOAT64(JSValue v)
{
    union {
        JSValue v;
        double d;
    } u;
    u.v = v;
    u.v += (uint64_t)JS_FLOAT64_TAG_ADDEND << 32;
    return u.d;
}

#define JS_NAN (0x7ff8000000000000 - ((uint64_t)JS_FLOAT64_TAG_ADDEND << 32))

static inline JSValue __JS_NewFloat64(double d)
{
    union {
        double d;
        uint64_t u64;
    } u;
    JSValue v;
    u.d = d;
    /* normalize NaN */
    if ((u.u64 & 0x7fffffffffffffff) > 0x7ff0000000000000)
        v = JS_NAN;
    else
        v = u.u64 - ((uint64_t)JS_FLOAT64_TAG_ADDEND << 32);
    return v;
}

#define JS_TAG_IS_FLOAT64(tag) ((unsigned)((tag) - JS_TAG_FIRST) >= (JS_TAG_FLOAT64 - JS_TAG_FIRST))

/* same as JS_VALUE_GET_TAG, but return JS_TAG_FLOAT64 with NaN boxing */
static inline int JS_VALUE_GET_NORM_TAG(JSValue v)
{
    uint32_t tag;
    tag = JS_VALUE_GET_TAG(v);
    if (JS_TAG_IS_FLOAT64(tag))
        return JS_TAG_FLOAT64;
    else
        return tag;
}

static inline bool JS_VALUE_IS_NAN(JSValue v)
{
    uint32_t tag;
    tag = JS_VALUE_GET_TAG(v);
    return tag == (JS_NAN >> 32);
}

#else /* !JS_NAN_BOXING */

typedef union JSValueUnion {
    int32_t int32;
    double float64;
    void *ptr;
    int32_t short_big_int;
} JSValueUnion;

typedef struct JSValue {
    JSValueUnion u;
    int64_t tag;
} JSValue;

#define JS_VALUE_GET_TAG(v) ((int32_t)(v).tag)
/* same as JS_VALUE_GET_TAG, but return JS_TAG_FLOAT64 with NaN boxing */
#define JS_VALUE_GET_NORM_TAG(v) JS_VALUE_GET_TAG(v)
#define JS_VALUE_GET_INT(v) ((v).u.int32)
#define JS_VALUE_GET_BOOL(v) ((v).u.int32)
#define JS_VALUE_GET_FLOAT64(v) ((v).u.float64)
#define JS_VALUE_GET_SHORT_BIG_INT(v) ((v).u.short_big_int)
#define JS_VALUE_GET_PTR(v) ((v).u.ptr)

/* msvc doesn't understand designated initializers without /std:c++20 */
#ifdef __cplusplus
static inline JSValue JS_MKPTR(int64_t tag, void *ptr)
{
    JSValue v;
    v.u.ptr = ptr;
    v.tag = tag;
    return v;
}
static inline JSValue JS_MKVAL(int64_t tag, int32_t int32)
{
    JSValue v;
    v.u.int32 = int32;
    v.tag = tag;
    return v;
}
static inline JSValue JS_MKNAN(void)
{
    JSValue v;
    v.u.float64 = NAN;
    v.tag = JS_TAG_FLOAT64;
    return v;
}
/* provide as macros for consistency and backward compat reasons */
#define JS_MKPTR(tag, ptr) JS_MKPTR(tag, ptr)
#define JS_MKVAL(tag, val) JS_MKVAL(tag, val)
#define JS_NAN             JS_MKNAN() /* alas, not a constant expression */
#else
#define JS_MKPTR(tag, p)   (JSValue){ (JSValueUnion){ .ptr = p }, tag }
#define JS_MKVAL(tag, val) (JSValue){ (JSValueUnion){ .int32 = val }, tag }
#define JS_NAN             (JSValue){ (JSValueUnion){ .float64 = NAN }, JS_TAG_FLOAT64 }
#endif

#define JS_TAG_IS_FLOAT64(tag) ((unsigned)(tag) == JS_TAG_FLOAT64)

static inline JSValue __JS_NewFloat64(double d)
{
    JSValue v;
    v.tag = JS_TAG_FLOAT64;
    v.u.float64 = d;
    return v;
}

static inline bool JS_VALUE_IS_NAN(JSValue v)
{
    union {
        double d;
        uint64_t u64;
    } u;
    if (v.tag != JS_TAG_FLOAT64)
        return 0;
    u.d = v.u.float64;
    return (u.u64 & 0x7fffffffffffffff) > 0x7ff0000000000000;
}

#endif /* !JS_NAN_BOXING */

#define JS_VALUE_IS_BOTH_INT(v1, v2) ((JS_VALUE_GET_TAG(v1) | JS_VALUE_GET_TAG(v2)) == 0)
#define JS_VALUE_IS_BOTH_FLOAT(v1, v2) (JS_TAG_IS_FLOAT64(JS_VALUE_GET_TAG(v1)) && JS_TAG_IS_FLOAT64(JS_VALUE_GET_TAG(v2)))

#define JS_VALUE_HAS_REF_COUNT(v) ((unsigned)JS_VALUE_GET_TAG(v) >= (unsigned)JS_TAG_FIRST)

/* special values */
#define JS_NULL      JS_MKVAL(JS_TAG_NULL, 0)
#define JS_UNDEFINED JS_MKVAL(JS_TAG_UNDEFINED, 0)
#define JS_FALSE     JS_MKVAL(JS_TAG_BOOL, 0)
#define JS_TRUE      JS_MKVAL(JS_TAG_BOOL, 1)
#define JS_EXCEPTION JS_MKVAL(JS_TAG_EXCEPTION, 0)
#define JS_UNINITIALIZED JS_MKVAL(JS_TAG_UNINITIALIZED, 0)

/* flags for object properties */
#define JS_PROP_CONFIGURABLE  (1 << 0)
#define JS_PROP_WRITABLE      (1 << 1)
#define JS_PROP_ENUMERABLE    (1 << 2)
#define JS_PROP_C_W_E         (JS_PROP_CONFIGURABLE | JS_PROP_WRITABLE | JS_PROP_ENUMERABLE)
#define JS_PROP_LENGTH        (1 << 3) /* used internally in Arrays */
#define JS_PROP_TMASK         (3 << 4) /* mask for NORMAL, GETSET, VARREF, AUTOINIT */
#define JS_PROP_NORMAL         (0 << 4)
#define JS_PROP_GETSET         (1 << 4)
#define JS_PROP_VARREF         (2 << 4) /* used internally */
#define JS_PROP_AUTOINIT       (3 << 4) /* used internally */

/* flags for JS_DefineProperty */
#define JS_PROP_HAS_SHIFT        8
#define JS_PROP_HAS_CONFIGURABLE (1 << 8)
#define JS_PROP_HAS_WRITABLE     (1 << 9)
#define JS_PROP_HAS_ENUMERABLE   (1 << 10)
#define JS_PROP_HAS_GET          (1 << 11)
#define JS_PROP_HAS_SET          (1 << 12)
#define JS_PROP_HAS_VALUE        (1 << 13)

/* throw an exception if false would be returned
   (JS_DefineProperty/JS_SetProperty) */
#define JS_PROP_THROW            (1 << 14)
/* throw an exception if false would be returned in strict mode
   (JS_SetProperty) */
#define JS_PROP_THROW_STRICT     (1 << 15)

#define JS_PROP_NO_ADD           (1 << 16) /* internal use */
#define JS_PROP_NO_EXOTIC        (1 << 17) /* internal use */
#define JS_PROP_DEFINE_PROPERTY  (1 << 18) /* internal use */
#define JS_PROP_REFLECT_DEFINE_PROPERTY (1 << 19) /* internal use */
/* internal use, with JS_PROP_NO_EXOTIC: the define names a member an exotic object already holds in the running
   world and has not named yet (an unknown record's member, JSConcolicHooks.own_key_mint), so [[Extensible]]
   does not refuse it — a record made non-extensible before its first enumeration held the member already. */
#define JS_PROP_MATERIALIZE      (1 << 20)
/* internal use, only in a COW delta's descriptor of an Array's `length`: the elements stood dense
   (JS_ArrayStorage). */
#define JS_PROP_DENSE_STORAGE    (1 << 21)

#ifndef JS_DEFAULT_STACK_SIZE
#define JS_DEFAULT_STACK_SIZE (1024 * 1024)
#endif

/* JS_Eval() flags */
#define JS_EVAL_TYPE_GLOBAL   (0 << 0) /* global code (default) */
#define JS_EVAL_TYPE_MODULE   (1 << 0) /* module code */
#define JS_EVAL_TYPE_DIRECT   (2 << 0) /* direct call (internal use) */
#define JS_EVAL_TYPE_INDIRECT (3 << 0) /* indirect call (internal use) */
#define JS_EVAL_TYPE_MASK     (3 << 0)

#define JS_EVAL_FLAG_STRICT   (1 << 3) /* force 'strict' mode */
/* INTERNAL: PARSE THE WHOLE SOURCE AS ONE PARENTHESISED FunctionExpression, PINNED TO END OF INPUT — see
   js_parse_fn_ctor_source. It has exactly two consumers and they are different questions, so read the one you
   are asking for:
     (1) THE PARSE. `s->fn_ctor_toplevel` routes the top-level parse to that entry, which is what §20.2.1.1.1
   CreateDynamicFunction step 23's goal-symbol parse needs and what HTML §8.1.8.1 "Event handlers" step 3.7
   needs to decide whether a handler body is parsable as a FunctionBody alone. Without it a Script parse
   accepts a body that CLOSES the wrapper and the engine runs what follows.
     (2) EVAL ORIGIN. `fd->from_eval` is `(eval_type == DIRECT || INDIRECT) && !FUNCTION_CTOR`: the source is
   the FUNCTION CONSTRUCTOR's body, not an eval — `new Function("...")` creates a function whose code has no
   eval origin, and CallSite#isEval must say so. The bit was `JS_EVAL_FLAG_UNUSED` and got its name from this
   half, which is why the name says nothing about (1).
     AT JS_EVAL_TYPE_GLOBAL, (2) IS ALREADY DECIDED BY THE TYPE — from_eval is false there whatever this flag
   says — so a GLOBAL compile carrying this flag is asking for the pin and for nothing else. That is what makes
   it usable by an algorithm that is neither an eval nor the Function constructor, without claiming to be one.
   THIS COMMENT USED TO OPEN "the source is the FUNCTION CONSTRUCTOR's body, not an eval" and stop there, which
   was true of the only caller there was and hid (1) entirely — an under-claim, so the reader who needed the
   pin was told there was nothing here for them. */
#define JS_EVAL_FLAG_FUNCTION_CTOR (1 << 4)
/* The script name eval code and a dynamic function's body are compiled under (ECMAScript §19.2.1.1
   "PerformEval ( source, strictCaller, direct )" and §20.2.1.1.1 "CreateDynamicFunction ( ctor, newTarget,
   kind, paramArgs, bodyArg )"). It names no script, so a host resolving a module specifier under it has no
   referrer base URL to read off it. */
#define JS_EVAL_SCRIPT_NAME "<input>"
/* compile but do not run. The result is an object with a
   JS_TAG_FUNCTION_BYTECODE or JS_TAG_MODULE tag. It can be executed
   with JS_EvalFunction(). */
#define JS_EVAL_FLAG_COMPILE_ONLY (1 << 5)
/* don't include the stack frames before this eval in the Error() backtraces */
#define JS_EVAL_FLAG_BACKTRACE_BARRIER (1 << 6)
/* allow top-level await in normal script. JS_Eval() returns a
   promise. Only allowed with JS_EVAL_TYPE_GLOBAL */
#define JS_EVAL_FLAG_ASYNC (1 << 7)
/* Return the compiled program as a CLOSURE instead of calling it, so the caller can dispatch it on the trampoline
   chain. Without this the program body runs in its own activation off the chain, and a loop inside it cannot park
   for the scheduler (gen_state != flow base) — which is why JS_EvalFunctionInternal DFAILs rather than running one.
   IT IS A STATEMENT ABOUT EXECUTION MECHANICS AND NOTHING ELSE — who runs the body — and in particular it is NOT a
   claim that the source is page-supplied text an eval is turning into code. That question is asked of the eval TYPE
   (see js_eval_is_string_to_code_sink), because ECMAScript §19.2.1.2 HostEnsureCanCompileStrings is performed by
   exactly two clauses, §19.2.1.1 PerformEval step 5 and §20.2.1.1.1 CreateDynamicFunction step 11, and those are
   JS_EVAL_TYPE_DIRECT and JS_EVAL_TYPE_INDIRECT. The two were conflated once, and the cost was that HTML §8.1.4.4
   "Calling scripts"'s run a classic script — a JS_EVAL_TYPE_GLOBAL program that announces no sink at all — could
   not ask for a trampolinable closure without asserting it was an eval. So this flag is available to an embedder
   compiling a `<script>` element's program, and JS_FlowNew is the same request made for a whole flow. */
#define JS_EVAL_FLAG_TRAMP_CLOSURE (1 << 8)
/* THIS PROGRAM'S SOURCE TEXT ARRIVED IN THE DOCUMENT'S OWN RESPONSE — an INLINE `<script>`. HTML §4.12.1 "The
   script element" splits a document's programs by exactly one attribute: `src` "denotes that instead of using
   the element's child text content as the script content, the script will be fetched from the specified URL",
   and the section's own conformance table names the halves "Inline classic scripts" and "External classic
   scripts". The split matters because the two halves have different SESSION-VARIANCE: the document is rendered
   per request, against this visitor's credentials, while a subresource bundle at a content-addressed URL is
   byte-identical for every visitor — which is the premise this whole engine rests on, that a logged-out visit
   is served the same bundle containing the auth and admin code that never runs.
   It rides down the whole nest exactly as eval-ness does, because it is a property of the SCRIPT and not of a
   function: a function declared inside an inline script is inline-script code too, and a DIRECT eval inherits
   it from its caller. Its ONE consumer is the object allocator, which stamps the records this half of the
   document builds so that JSConcolicHooks.publish can tell them from the bundle's own. */
#define JS_EVAL_FLAG_INLINE_SCRIPT (1 << 9)

typedef JSValue JSCFunction(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv);
typedef JSValue JSCFunctionMagic(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic);
typedef JSValue JSCFunctionData(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic, JSValueConst *func_data);
typedef JSValue JSCClosure(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic, void *opaque);

typedef struct JSMallocFunctions {
    void *(*js_calloc)(void *opaque, size_t count, size_t size);
    void *(*js_malloc)(void *opaque, size_t size);
    void (*js_free)(void *opaque, void *ptr);
    void *(*js_realloc)(void *opaque, void *ptr, size_t size);
} JSMallocFunctions;

// Debug trace system: the debug output will be produced to the dump stream (currently
// stdout) if dumps are enabled and JS_SetDumpFlags is invoked with the corresponding
// bit set.
#define JS_DUMP_BYTECODE_FINAL   0x01  /* dump pass 3 final byte code */
#define JS_DUMP_BYTECODE_PASS2   0x02  /* dump pass 2 code */
#define JS_DUMP_BYTECODE_PASS1   0x04  /* dump pass 1 code */
#define JS_DUMP_BYTECODE_HEX     0x10  /* dump bytecode in hex */
#define JS_DUMP_BYTECODE_PC2LINE 0x20  /* dump line number table */
#define JS_DUMP_BYTECODE_STACK   0x40  /* dump compute_stack_size */
#define JS_DUMP_BYTECODE_STEP    0x80  /* dump executed bytecode */
#define JS_DUMP_READ_OBJECT     0x100  /* dump the marshalled objects at load time */
#define JS_DUMP_FREE            0x200  /* dump every object free */
#define JS_DUMP_GC              0x400  /* dump the occurrence of the automatic GC */
#define JS_DUMP_GC_FREE         0x800  /* dump objects freed by the GC */
#define JS_DUMP_MODULE_RESOLVE 0x1000  /* dump module resolution steps */
#define JS_DUMP_PROMISE        0x2000  /* dump promise steps */
#define JS_DUMP_LEAKS          0x4000  /* dump leaked objects and strings in JS_FreeRuntime */
/* 0x8000 WAS JS_DUMP_ATOM_LEAKS, and it is gone rather than kept as a name. The atom walk it gated is
   unconditional now, for the reason stated at the gc_obj_list census it stands beside: a leak report that
   exists only in some builds reports only some leaks, and no host in this tree ever set this bit — so every
   leaked interned string and private Symbol was invisible in every run. A flag whose only reader has been
   deleted is a setting a caller can turn on to no effect, which is the same concealment as a default over a
   field nobody writes. JS_ABORT_ON_LEAKS drops the bit with it. */
#define JS_DUMP_MEM           0x10000  /* dump memory usage in JS_FreeRuntime */
#define JS_DUMP_OBJECTS       0x20000  /* dump objects in JS_FreeRuntime */
#define JS_DUMP_ATOMS         0x40000  /* dump atoms in JS_FreeRuntime */
#define JS_DUMP_SHAPES        0x80000  /* dump shapes in JS_FreeRuntime */
/* Abort on what JS_FreeRuntime's leak reports found. This is the RELEASE-build verdict: in dev the object,
   realm, step-machine and atom censuses each carry their own DCHECK, which aborts at the report naming what
   leaked, and those are compiled out at APICLIENT_DEV=0. check_dump_flag tests ALL the bits it is given, so
   this asks for the abort bit and JS_DUMP_LEAKS together. */
#define JS_ABORT_ON_LEAKS    0x104000

// Finalizers run in LIFO order at the very end of JS_FreeRuntime.
// Intended for cleanup of associated resources; the runtime itself
// is no longer usable.
typedef void JSRuntimeFinalizer(JSRuntime *rt, void *arg);

typedef struct JSGCObjectHeader JSGCObjectHeader;

JS_EXTERN JSRuntime *JS_NewRuntime(void);
/* info lifetime must exceed that of rt */
JS_EXTERN void JS_SetRuntimeInfo(JSRuntime *rt, const char *info);
/* use 0 to disable memory limit */
JS_EXTERN void JS_SetMemoryLimit(JSRuntime *rt, size_t limit);
JS_EXTERN void JS_SetDumpFlags(JSRuntime *rt, uint64_t flags);
JS_EXTERN uint64_t JS_GetDumpFlags(JSRuntime *rt);
/* The live JS object count at which a whole-heap collection is owed; (size_t)-1 owes none. */
JS_EXTERN size_t JS_GetGCThreshold(JSRuntime *rt);
JS_EXTERN void JS_SetGCThreshold(JSRuntime *rt, size_t gc_threshold);
/* use 0 to disable maximum stack size check */
JS_EXTERN void JS_SetMaxStackSize(JSRuntime *rt, size_t stack_size);
/* should be called when changing thread to update the stack top value
   used to check stack overflow. */
JS_EXTERN void JS_UpdateStackTop(JSRuntime *rt);
JS_EXTERN JSRuntime *JS_NewRuntime2(const JSMallocFunctions *mf, void *opaque);
JS_EXTERN void JS_FreeRuntime(JSRuntime *rt);
JS_EXTERN void *JS_GetRuntimeOpaque(JSRuntime *rt);
JS_EXTERN void JS_SetRuntimeOpaque(JSRuntime *rt, void *opaque);
JS_EXTERN int JS_AddRuntimeFinalizer(JSRuntime *rt,
                                     JSRuntimeFinalizer *finalizer, void *arg);
typedef void JS_MarkFunc(JSRuntime *rt, JSGCObjectHeader *gp);
JS_EXTERN void JS_MarkValue(JSRuntime *rt, JSValueConst val,
                            JS_MarkFunc *mark_func);
JS_EXTERN void JS_RunGC(JSRuntime *rt);
/* The cycle collection as steps. JS_GCBegin starts one; JS_GCStep advances it by at most `budget` units of
   collector work (objects and edges visited, slots released, the object a step ends on handled whole) and
   returns true when its cycles are freed and it is idle. The trial comes first (the decref phase, then the
   scan): a step restarts a trial that any store into the graph, GC object birth or death, or WeakRef deref has
   followed since it began; JS_MutatorEnter announces a store the engine cannot see (an embedder record its mark
   function walks). The scan's last step leaves a verdict, and the steps after it free what the verdict names.
   Between those steps the mutator may run: a member not yet freed is whole but may hold members already torn
   down, so a table that names objects without counting them asks JS_GCCondemned before reading an entry.
   JS_SetGCDriven(rt, true) makes the allocation threshold owe a collection (JS_GCOwed) instead of running one,
   for an embedder whose scheduler drives the steps; JS_RunGC drives one to its end. */
JS_EXTERN void JS_SetGCDriven(JSRuntime *rt, bool driven);
JS_EXTERN bool JS_GCOwed(JSRuntime *rt);
/* Owe a collection in a driven runtime now, whatever the threshold says: the embedder has a reason of its own (RAM
   pressure). The next step it drives begins it. */
JS_EXTERN void JS_GCOwe(JSRuntime *rt);
/* A residency span, for an embedder moving a holder of its own out of the heap and back (a sold flow's release and
   its restore): a JS object born inside one is the embedder's rebuild, not the program's, so it counts toward no
   threshold crossing (JSGCCycleStats' `residency_births`). Spans nest. */
JS_EXTERN void JS_GCResidencyBegin(JSRuntime *rt);
JS_EXTERN void JS_GCResidencyEnd(JSRuntime *rt);
JS_EXTERN void JS_GCBegin(JSRuntime *rt);
/* A release scope, for an embedder tearing down a holder of its own (a sold flow). Between the two calls, a
   release that leaves a GC object's count positive notes the object when it was born after fork generation
   `floor_gen` (JS_ObjFlowGen). A scope that noted any owes a collection over their neighbourhood: what they
   reach through objects born after the floor, with everything else held as a root. JS_GCOwed then answers true
   and JS_GCBegin begins it, oldest scope first; a whole-heap collection takes every closed scope. */
JS_EXTERN void JS_GCReleaseScopeBegin(JSRuntime *rt, uint32_t floor_gen);
JS_EXTERN void JS_GCReleaseScopeEnd(JSRuntime *rt);
JS_EXTERN bool JS_GCStep(JSRuntime *rt, uint64_t budget);
JS_EXTERN void JS_MutatorEnter(JSRuntime *rt);
typedef struct JSGCCycleStats {
    int step;              /* where the current collection stands: 0 idle */
    bool owed;             /* a collection is owed and not begun */
    uint64_t work;         /* lifetime: collector work, every phase */
    uint64_t steps;        /* lifetime: steps taken */
    uint64_t restarts;     /* lifetime: trials restarted */
    uint64_t collections;  /* lifetime: collections finished */
    uint64_t freed;        /* lifetime: GC objects freed as cycles */
    uint64_t decref_step_max, scan_step_max;   /* lifetime: the most work one step of each trial phase did */
    uint64_t free_step_max;                    /* lifetime: the most work one step of a freeing did */
    uint64_t object_work_max;                  /* lifetime: the most work one object's visit did */
    uint64_t scoped, scoped_work;              /* lifetime: scoped collections finished, and their work */
    /* Lifetime, over the scoped collections finished: the JS objects their trials joined, and the JS objects live
       when each trial was seeded. A trial over one scope's neighbourhood joins fewer than were live; one over the
       whole runtime joins them all. */
    uint64_t scoped_joined, scoped_live;
    /* The standing collection answers the growth's threshold crossing: a whole-heap one begun while the crossing
       was owed, whose work the births retired. A scoped one, or one only JS_GCOwe owed, answers the embedder's
       residency. */
    bool crossing;
    uint64_t host;         /* lifetime: whole-heap collections only JS_GCOwe owed, finished */
    /* The program's JS object births less its deaths since the last crossing collection began and the growth that
       owes the next one, the survivors that collection left (live and absent objects), the objects absent now
       (JS_FlowGraphSettle), and the births inside residency spans (lifetime). */
    int64_t growth;
    uint64_t births_owe, survivors;
    int64_t absent;
    uint64_t residency_births;
    /* The work the standing (or last) collection did so far. */
    uint64_t cycle_work;
    /* Lifetime: the births counted toward a crossing, and the JS objects live at the begin of each whole-heap
       collection that answers one, summed. */
    uint64_t births_life, input;
} JSGCCycleStats;
JS_EXTERN void JS_GCCycleStats(JSRuntime *rt, JSGCCycleStats *out);
JS_EXTERN bool JS_IsLiveObject(JSRuntime *rt, JSValueConst obj);
/* Whether a standing collection's verdict frees `val` (an object) or `ctx`: true from the verdict until the
   collection is idle, so for a member torn down and for one still whole. */
JS_EXTERN bool JS_GCCondemned(JSRuntime *rt, JSValueConst val);
JS_EXTERN bool JS_GCCondemnedRealm(JSContext *ctx);

JS_EXTERN JSContext *JS_NewContext(JSRuntime *rt);
JS_EXTERN void JS_FreeContext(JSContext *s);
JS_EXTERN JSContext *JS_DupContext(JSContext *ctx);
/* IS THIS EXCEPTION THE RUNTIME'S OWN OUT OF MEMORY? A pointer comparison against the singleton the throw
   hands out — it runs none of the page's code, which is what lets a C activation ask at all. */
JS_EXTERN bool JS_IsOutOfMemoryError(JSContext *ctx, JSValueConst v);

/* A REALM IS BEING TORN DOWN — the host's chance to release what it hung off that realm, called for EVERY
 * realm of the runtime once its last reference is gone and before the realm releases any of its own.
 *
 * IT IS WHERE PER-REALM HOST STATE DIES because it is the only place that can be: a realm's last reference is
 * normally released by the COLLECTOR (every C function object in a realm holds a counted reference to it, so a
 * realm nothing points at is a cycle), which means no host call ever precedes it and no host list can be sure
 * it still names a live realm. The hook may release JSValues and free its own records; it must not assume the
 * collector is idle, since it can be running inside one.
 * A realm that never held any host state is handed over too — a hook that had to be told which realms matter
 * would be that list of them, kept in the place this exists to make unnecessary. */
typedef void JSContextTeardownFunc(JSRuntime *rt, JSContext *ctx);
JS_EXTERN void JS_SetContextTeardownHook(JSRuntime *rt, JSContextTeardownFunc *cb);

/* THE COUNTED REFERENCES A HOST HUNG OFF A REALM, DECLARED TO THE COLLECTOR — the other half of the hook above,
 * and the half without which that one can never fire.
 *
 * A host record reached through JS_GetContextOpaque is not a GC object, so JS_MarkContext walks a realm without
 * ever naming what the record holds. Every reference in it is then one gc_decref cannot subtract, so each object
 * it names keeps a refcount nothing in the heap accounts for, reads as EXTERNALLY ROOTED, and gc_scan revives
 * the whole graph behind it. When one of those references points back INTO the realm — a Window, its
 * WindowProxy, its `document` — the realm is a cycle with one edge the collector cannot see and is uncollectable
 * for the life of the runtime: the teardown hook that would release the record fires only when the realm dies,
 * and the record is exactly what stops it dying. That is not a slow leak, it is a permanent one, and it is
 * unbounded in a host that mints a realm per navigable.
 *
 * MEASURED, WHICH IS WHY THIS EXISTS RATHER THAN A NOTE SAYING IT SHOULD: every child navigable's realm in
 * web-platform-tests' html/browsers survived to JS_FreeRuntime, whose gc_obj_list walk then reported the entire
 * page — Window, document, every function object — as a leak with nothing in the report naming an owner. It was
 * the single largest abort cause in that directory, above every spec failure in it.
 *
 * THE HOOK REPORTS EXACTLY WHAT THE RECORD OWNS, ONCE EACH: the same list its teardown releases, which is why a
 * host writes the two as ONE list with two consumers. Marking a reference twice, or marking one the record does
 * not own, makes gc_decref over-subtract and frees an object that is still live — the failure mode is a
 * use-after-free rather than a leak, so the list is not a place to be generous. It is called during a collection
 * (from gc_decref and again from gc_scan) and must do nothing but report. */
typedef void JSContextMarkFunc(JSRuntime *rt, JSContext *ctx, JS_MarkFunc *mark_func);
JS_EXTERN void JS_SetContextMarkHook(JSRuntime *rt, JSContextMarkFunc *cb);

/* THE DECLARED HOOK, so a host can state at the birth of a record that the collector will read it — the same
 * reason JS_ContextRefCount is exposed, and not a decision input either. It exists because this file CANNOT
 * make that assertion itself: whether a record holds counted references OF THIS RUNTIME is known only to the
 * host that shaped it (run-test262's agent record holds the parent runtime's values and correctly declares no
 * hook), so an assert at JS_SetContextOpaque would fire on a record that is perfectly well formed. */
JS_EXTERN JSContextMarkFunc *JS_GetContextMarkHook(JSRuntime *rt);

/* A REALM'S REFERENCE COUNT, for stating an ownership invariant where one is being handed over. Not a decision
 * input — a host that branches on this is guessing at a lifetime the collector owns. */
JS_EXTERN int JS_ContextRefCount(JSContext *ctx);

/* WHICH EDGES THAT COUNT IS MADE OF — the same reading broken down by the FUNCTION that took each reference,
 * under the same restriction: it STATES who holds a realm and decides nothing.
 *
 * IT EXISTS BECAUSE THE COUNT ALONE NAMES NOBODY. A host census can report that every live child realm is held
 * by some thousands of references and cannot name one of them, so a reader who wants to give a realm back has
 * nothing to aim at and no way to score a repair: an edge removed and an edge never taken read alike in a
 * total. These three make that total an addition of parts a reader can enumerate.
 *
 * THE ORIGIN IS A FUNCTION NAME AND IT IS DERIVED, not a list anyone keeps: every increment of a realm's count
 * goes through one function, which inside quickjs.c is spelled so that the CALLER's `__func__` comes with it.
 * A take site added later rows up under its own name with nothing to edit; the exported JS_DupContext is
 * outside that spelling and rows up as `JS_DupContext_exported`, which is how a caller in another translation
 * unit makes itself visible instead of hiding inside somebody else's row.
 *
 * `taken` IS GROSS AND JS_ContextRefReleased IS NOT ATTRIBUTED. A release is charged to no origin, because
 * charging one means storing the origin WITH each reference and a realm's references live in places that have
 * no room for it. So the three reconcile as `1 + the sum of taken - released == JS_ContextRefCount(ctx)` — an
 * identity rather than an expectation, asserted at every take and every release — and a caller that publishes
 * the breakdown publishes `released` beside it so a reader can perform the same addition. Where `released` is
 * 0 the breakdown IS the live attribution; where it is not, it is the gross takes and says so.
 *
 * A BUILD WITH NO ATTRIBUTION ANSWERS -1, from the count and from `taken`. Zero is a population a realm can
 * genuinely have, so "this build does not watch references" would be indistinguishable from "nothing holds
 * this realm"; -1 is a value neither can take, which makes the absence a positive statement. In such a build
 * JS_ContextRefSite answers NULL and must not be called at all — the count of -1 is what says so.
 *
 * `i` IS IN [0, JS_ContextRefSiteCount(ctx)) AND THE ORDER IS ARRIVAL: the row a realm opened first comes
 * first, which is stable within one realm and is NOT comparable between two. The name returned is a literal of
 * the engine's own image and outlives the realm; `taken` may be NULL. */
JS_EXTERN int JS_ContextRefSiteCount(JSContext *ctx);
JS_EXTERN const char *JS_ContextRefSite(JSContext *ctx, int i, int *taken);
JS_EXTERN int JS_ContextRefReleased(JSContext *ctx);

/* A REF-COUNTED VALUE'S REFERENCE COUNT, for the same purpose and under the same restriction as the realm's
 * above: STATING an ownership invariant, never deciding on one. A host that branches on this is guessing at a
 * lifetime the collector owns; a host that ASSERTS on it is saying, at the one moment the answer is decidable,
 * exactly who is allowed to be holding a value.
 *
 * MEASURED, like its sibling. An accessor that hands out an owned reference to internal state — IndexedDB
 * §5.5's list of database changes — had three callers and one of them dropped its reference without giving it
 * back. The value was an empty Array, so the entire consequence was invisible in every census except one: an
 * Array holds Array.prototype, Array.prototype holds the realm's function objects, and each of those holds the
 * REALM, so one leaked reference to an empty Array made a whole browser immortal (2612 Functions, 408 shapes,
 * a JSContext at refcount 3108) and the leak walk named nothing but three anonymous Arrays. The assert this
 * exists for fires at the transaction that dropped it instead.
 *
 * The value must be one that HAS a reference count — a number, a boolean and a short string are copied rather
 * than shared, so an invariant stated over one is a statement about nothing, and asking is asserted against. */
JS_EXTERN int JS_ValueRefCount(JSValueConst v);

/* Every edge a GC object's own mark reports, whichever list a standing collection has moved the object to: `fn`
 * is called once per edge with the GC object it names, so the count of calls naming an object, against
 * JS_ValueRefCount, leaves the references held from outside the graph (a C record, a COW delta entry, a host
 * static). A walk of the whole heap that reads edges and changes nothing; `fn` allocates nothing of the runtime's
 * and runs no JS. */
typedef void JSGCEdgeFunc(void *opaque, const void *target);
JS_EXTERN void JS_GCEdgesEach(JSRuntime *rt, JSGCEdgeFunc *fn, void *opaque);

/* THE CHAIN BY WHICH A REALM IS KEPT — a breadth-first walk over GC edges from every object a reference outside
 * the graph holds (JS_REF_COUNT above the edges naming it) to `target`'s context, printed with JS_DumpGCObject
 * from the target back to the root it was reached from. False, printing nothing, when no root reaches it (the
 * next collection frees it). O(objects log objects); reads edges and changes nothing. A diagnostic for a realm
 * a census expected to be collectable. */
JS_EXTERN bool JS_GCDumpRootPath(JSRuntime *rt, JSContext *target);

/* The realm's serial: minted from its runtime's counter at creation and never reused, so a record that outlives
   a realm can name it without a pointer a later realm may be allocated at. Nonzero. */
JS_EXTERN uint64_t JS_GetContextSerial(JSContext *ctx);
JS_EXTERN void *JS_GetContextOpaque(JSContext *ctx);
JS_EXTERN void JS_SetContextOpaque(JSContext *ctx, void *opaque);
JS_EXTERN JSRuntime *JS_GetRuntime(JSContext *ctx);
JS_EXTERN void JS_SetClassProto(JSContext *ctx, JSClassID class_id, JSValue obj);
JS_EXTERN JSValue JS_GetClassProto(JSContext *ctx, JSClassID class_id);
/* THIS REALM'S INTRINSIC CONSTRUCTOR FOR A CLASS — the mirror of the two above, and the only sound way for C
   to reach the object a spec step names as `%DataView%`, `%Map%` or `%URL%`. It is not `JS_GetClassProto(id)`'s
   `constructor` property: that property is WRITABLE, so a page can redirect an internal `! Construct(…)` at
   anything it likes, and an engine that read it would be running the page's code where the standard says the
   step is infallible. And it is PER REALM for the same reason the prototype is — a C member runs in the realm
   that defined it (js_call_c_function takes `ctx` from the function object), so one remembered constructor
   would answer every document with the first realm's.
   The engine populates a class's slot wherever the class's constructor is DEFINED (JS_SetConstructor and every
   spelling that reaches it), so a host whose interface object goes through JS_SetConstructor has nothing to
   declare. JS_SetClassCtor is for a host that mints an interface object some other way; `obj` is CONSUMED.
   JS_GetClassCtor's answer is OWNED, and reading a slot this realm never populated is fatal in dev — a missing
   intrinsic is a realm that was built without it, never a null to test for. */
JS_EXTERN void JS_SetClassCtor(JSContext *ctx, JSClassID class_id, JSValue obj);
JS_EXTERN JSValue JS_GetClassCtor(JSContext *ctx, JSClassID class_id);
JS_EXTERN JSValue JS_GetFunctionProto(JSContext *ctx);

/* THE REALM A FUNCTION OBJECT ANSWERS FOR — ECMAScript §7.3.24 "GetFunctionRealm ( func )", the operation a
   spec step spells `? GetFunctionRealm(f)`. Step 1 answers a function that HAS a [[Realm]] slot with it; steps
   2 and 3 forward a bound function to its [[BoundTargetFunction]] and a Proxy to its [[ProxyTarget]], so
   `f.bind().bind()` and `new Proxy(new Proxy(f, h), h)` answer for `f`; step 4 falls back to `ctx`.
   IT IS EXPORTED BECAUSE A HOST STEP ASKS FOR IT BY NAME. HTML §3.2.3 "HTML element constructors" step 11.1 is
   `Let realm be ? GetFunctionRealm(NewTarget)`, and NewTarget is whatever the page passed to `Reflect.construct`
   or wrote after `new` — so the realm a custom element's fallback prototype comes from is the PAGE's choice and
   cannot be derived from the running one.
   THE ANSWER IS BORROWED, NOT OWNED: no reference is taken, exactly as `JS_GetRuntime` takes none. It is valid
   while the caller holds `func_obj`, which is what keeps the realm reachable — a function object references the
   realm it was minted in, so the realm cannot die under a live reference to a function that names it.
   NULL IS A THROW AND NOT AN ABSENCE — it is the `?` in the spec's own spelling. Step 3.a is
   `Perform ? ValidateNonRevokedProxy(func)` (ECMAScript §10.5.14), so a REVOKED Proxy anywhere along the chain
   raises a TypeError on `ctx` and answers NULL; every other input answers a realm. A caller propagates it.
   IT IS NOT WEB IDL'S "associated realm", and the difference is exactly steps 2 and 3. Web IDL §3.1
   "JavaScript environment" defines that term only "for non-exotic function objects (i.e. not callable proxies,
   and not bound functions)", where it is "the value of the function object's [[Realm]] internal slot" — this
   operation's step 1, and the same answer. For the two exotic kinds the standard defines NO association, so a
   caller reaching for Web IDL's term gets a defined answer here where its own standard gives none; that is a
   choice the caller is making and states, never a step it is performing. */
JS_EXTERN JSContext *JS_GetFunctionRealm(JSContext *ctx, JSValueConst func_obj);
/* The same for a report about the call of `func`: a revoked Proxy, or a value that is no function, answers `ctx`. */
JS_EXTERN JSContext *JS_GetCallRealm(JSContext *ctx, JSValueConst func);

/* the following functions are used to select the intrinsic object to
   save memory */
JS_EXTERN JSContext *JS_NewContextRaw(JSRuntime *rt);
JS_EXTERN int JS_AddIntrinsicBaseObjects(JSContext *ctx);
JS_EXTERN int JS_AddIntrinsicDate(JSContext *ctx);
JS_EXTERN int JS_AddIntrinsicEval(JSContext *ctx);
JS_EXTERN void JS_AddIntrinsicRegExpCompiler(JSContext *ctx);
JS_EXTERN int JS_AddIntrinsicRegExp(JSContext *ctx);
JS_EXTERN int JS_AddIntrinsicJSON(JSContext *ctx);
JS_EXTERN int JS_AddIntrinsicProxy(JSContext *ctx);
JS_EXTERN int JS_AddIntrinsicMapSet(JSContext *ctx);
JS_EXTERN int JS_AddIntrinsicTypedArrays(JSContext *ctx);
JS_EXTERN int JS_AddIntrinsicPromise(JSContext *ctx);
JS_EXTERN int JS_AddIntrinsicBigInt(JSContext *ctx);
JS_EXTERN int JS_AddIntrinsicWeakRef(JSContext *ctx);
JS_EXTERN int JS_AddIntrinsicShadowRealm(JSContext *ctx);
JS_EXTERN int JS_AddIntrinsicDOMException(JSContext *ctx);
JS_EXTERN int JS_AddIntrinsicAToB(JSContext *ctx);

/* for equality comparisons and sameness */
JS_EXTERN int JS_IsEqual(JSContext *ctx, JSValueConst op1, JSValueConst op2);
JS_EXTERN bool JS_IsStrictEqual(JSContext *ctx, JSValueConst op1, JSValueConst op2);
/* ECMAScript §13.10.1's `<`, `<=`, `>` and `>=` (`opcode` is OP_lt, OP_lte, OP_gt or OP_gte, as the concolic `rel`
   hook is handed it) over two operands that carry no object, so no ToPrimitive runs page code: 1 or 0, or -1
   with an exception pending. */
JS_EXTERN int JS_IsRelated(JSContext *ctx, JSValueConst op1, JSValueConst op2, int opcode);
JS_EXTERN bool JS_IsSameValue(JSContext *ctx, JSValueConst op1, JSValueConst op2);
/* Similar to same-value equality, but +0 and -0 are considered equal. */
JS_EXTERN bool JS_IsSameValueZero(JSContext *ctx, JSValueConst op1, JSValueConst op2);

/* Only used for running 262 tests. TODO(saghul) add build time flag. */
JS_EXTERN JSValue js_string_codePointRange(JSContext *ctx, JSValueConst this_val,
                                           int argc, JSValueConst *argv);

JS_EXTERN void *js_calloc_rt(JSRuntime *rt, size_t count, size_t size);
JS_EXTERN void *js_malloc_rt(JSRuntime *rt, size_t size);
JS_EXTERN void js_free_rt(JSRuntime *rt, void *ptr);
JS_EXTERN void *js_realloc_rt(JSRuntime *rt, void *ptr, size_t size);
/* WHATWG base64, the encoder half — the engine's own, so a host that has to put bytes on a text channel binds
   this rather than growing a second implementation of a codec the spec already made this engine implement. */
JS_EXTERN size_t JS_Base64EncodedSize(size_t len);
JS_EXTERN size_t JS_Base64Encode(char *dst, size_t dst_size, const uint8_t *src, size_t len);
JS_EXTERN size_t JS_Base64DecodedMax(size_t len);
JS_EXTERN size_t JS_Base64Decode(uint8_t *dst, size_t dst_size, const char *src, size_t len, int *err);

JS_EXTERN size_t js_malloc_usable_size_rt(JSRuntime *rt, const void *ptr);
JS_EXTERN void *js_mallocz_rt(JSRuntime *rt, size_t size);

JS_EXTERN void *js_calloc(JSContext *ctx, size_t count, size_t size);
JS_EXTERN void *js_malloc(JSContext *ctx, size_t size);
JS_EXTERN void js_free(JSContext *ctx, void *ptr);
JS_EXTERN void *js_realloc(JSContext *ctx, void *ptr, size_t size);
JS_EXTERN size_t js_malloc_usable_size(JSContext *ctx, const void *ptr);
JS_EXTERN void *js_realloc2(JSContext *ctx, void *ptr, size_t size, size_t *pslack);
JS_EXTERN void *js_mallocz(JSContext *ctx, size_t size);
JS_EXTERN char *js_strdup(JSContext *ctx, const char *str);
JS_EXTERN char *js_strndup(JSContext *ctx, const char *s, size_t n);

typedef struct JSMemoryUsage {
    int64_t malloc_size, malloc_limit, memory_used_size;
    int64_t malloc_count;
    int64_t memory_used_count;
    int64_t atom_count, atom_size;
    int64_t str_count, str_size;
    int64_t obj_count, obj_size;
    int64_t prop_count, prop_size;
    int64_t shape_count, shape_size;
    int64_t js_func_count, js_func_size, js_func_code_size;
    int64_t js_func_pc2line_count, js_func_pc2line_size;
    int64_t c_func_count, array_count;
    int64_t fast_array_count, fast_array_elements;
    int64_t binary_object_count, binary_object_size;
} JSMemoryUsage;

JS_EXTERN void JS_ComputeMemoryUsage(JSRuntime *rt, JSMemoryUsage *s);
/* The counts the runtime keeps where it allocates and frees, O(1) to read: the allocator's live blocks and bytes,
   the JS objects created and not freed, the atoms, and the hashed shapes. JS_ComputeMemoryUsage is the walk;
   JS_LiveCountsAgree answers whether its object count is the running one, at rest; the other three it copies. */
/* `backing_size` is what the runtime holds of its backing allocator, each request at the size it asked for (its
   arenas, free blocks included, its large blocks and itself); `malloc_size` the part of it handed out. */
typedef struct JSLiveCounts {
    int64_t malloc_count, malloc_size, backing_size, objects, atoms, hashed_shapes;
} JSLiveCounts;
JS_EXTERN void JS_GetLiveCounts(JSRuntime *rt, JSLiveCounts *out);
JS_EXTERN int JS_LiveCountsAgree(JSRuntime *rt, const JSMemoryUsage *walk);
/* The C library blocks the live objects' records own (a class's JSRecordLayout not in runtime memory): each
   record and everything its layout says it owns, and a record a host allocator holds whose fields' blocks are the
   runtime's, measured by `block` as JS_FlowGraphBlocks's is. One walk of
   every GC object list, allocating nothing; the values a record names are the runtime's. */
JS_EXTERN size_t JS_RecordHeldBlocks(JSRuntime *rt, size_t (*block)(const void *p));
/* Visits the record of every live object of class `id` with the blocks its layout owns beneath it, measured by
   `block` (the record's own excluded), over the walk JS_RecordHeldBlocks makes; allocates nothing. The record is
   borrowed for the visit, which must not run JavaScript or allocate in the runtime. */
JS_EXTERN void JS_RecordsOfClassEach(JSRuntime *rt, JSClassID id, size_t (*block)(const void *p),
                                     void (*visit)(const void *rec, size_t owned, void *ud), void *ud);
JS_EXTERN void JS_DumpMemoryUsage(FILE *fp, const JSMemoryUsage *s, JSRuntime *rt);
/* The runtime's backing bytes (JSLiveCounts' `backing_size`) by what holds them, one walk of the arenas, the GC
   object lists, the string list and the job queues, allocating nothing. Each block is counted at what its backing
   request costs (a small block at its size class, a large one with its prefix), so the rows sum to `backing_size`;
   `unwalked` is what no row reaches (ropes, class-private blocks outside records, compile-time buffers), stated
   rather than assumed zero. The object rows hold each object's block, its property array, a fast array's elements,
   a function's closure-cell array and a record's runtime-memory blocks; `flow_born` is the part of those rows whose
   objects a flow created (generation above zero) rather than the baseline. */
typedef enum JSHeapOwner {
    JS_HEAP_ARENA_FREE,   /* small-block arenas' free blocks and headers */
    JS_HEAP_PLAIN,        /* ordinary objects */
    JS_HEAP_ARRAYS,       /* arrays and arguments objects */
    JS_HEAP_FUNCTIONS,    /* function objects of every kind */
    JS_HEAP_PROMISES,     /* promises and their resolving functions */
    JS_HEAP_COROUTINES,   /* generator and async objects */
    JS_HEAP_HOST,         /* the embedder's classes */
    JS_HEAP_BUILTIN,      /* every other built-in class */
    JS_HEAP_BYTECODE,     /* function bytecode with its line table, source and network sites */
    JS_HEAP_SHAPES,
    JS_HEAP_VAR_REFS,     /* closure cells */
    JS_HEAP_ACTIVATIONS,  /* async activations with their frames */
    JS_HEAP_FRAMES,       /* heap call frames with their locals: the stacks of running and parked flows */
    JS_HEAP_STEPS,        /* built-ins' step machines */
    JS_HEAP_CONTEXTS,     /* realms with their prototype and constructor tables */
    JS_HEAP_STRINGS,
    JS_HEAP_ATOMS,        /* atom strings, the atom table and its hash */
    JS_HEAP_JOBS,         /* queued jobs and tasks */
    JS_HEAP_RUNTIME,      /* the runtime, its class table and its shape hash */
    JS_HEAP_BUFFERS,      /* ArrayBuffers' records and the data they allocated */
    JS_HEAP_UNWALKED,
    JS_HEAP_OWNER_N
} JSHeapOwner;
/* The heap call frames of `frames` by the bit length of each one's backing bytes (the frame with its locals). */
#define JS_HEAP_FRAME_BITS 32
typedef struct JSHeapCensus {
    size_t own[JS_HEAP_OWNER_N];
    size_t flow_born;
    size_t frame_n[JS_HEAP_FRAME_BITS], frame_bytes[JS_HEAP_FRAME_BITS];
    /* the frame buffers several frames share (each counted once in `frames`), the frames sharing them, and their
       backing bytes */
    size_t frame_shared_bufs, frame_sharers, frame_shared_bytes;
} JSHeapCensus;
JS_EXTERN void JS_HeapCensus(JSRuntime *rt, JSHeapCensus *out);
JS_EXTERN const char *JS_HeapOwnerName(JSHeapOwner k);

/* atom support */
#define JS_ATOM_NULL 0

JS_EXTERN JSAtom JS_NewAtomLen(JSContext *ctx, const char *str, size_t len);
JS_EXTERN JSAtom JS_NewAtom(JSContext *ctx, const char *str);
JS_EXTERN JSAtom JS_NewAtomUInt32(JSContext *ctx, uint32_t n);
JS_EXTERN JSAtom JS_DupAtom(JSContext *ctx, JSAtom v);
JS_EXTERN JSAtom JS_DupAtomRT(JSRuntime *rt, JSAtom v);
JS_EXTERN void JS_FreeAtom(JSContext *ctx, JSAtom v);
JS_EXTERN void JS_FreeAtomRT(JSRuntime *rt, JSAtom v);
#define JS_FreeAtoms(ctx, ...) JS_CALLX_(JS_FreeAtom, ctx, JS_COUNT_ARGS(__VA_ARGS__), __VA_ARGS__)
#define JS_FreeAtomsRT(rt, ...) JS_CALLX_(JS_FreeAtomRT, rt, JS_COUNT_ARGS(__VA_ARGS__), __VA_ARGS__)
JS_EXTERN JSValue JS_AtomToValue(JSContext *ctx, JSAtom atom);
JS_EXTERN JSValue JS_AtomToString(JSContext *ctx, JSAtom atom);
JS_EXTERN const char *JS_AtomToCStringLen(JSContext *ctx, size_t *plen, JSAtom atom);
static inline const char *JS_AtomToCString(JSContext *ctx, JSAtom atom)
{
    return JS_AtomToCStringLen(ctx, NULL, atom);
}
/* §7.1.21 ToPropertyKey ( arg ) folded into an atom — the CONVERSION FAMILY, so it carries its call site for
   the reason stated in full at JS_ToStringAt below. */
JS_EXTERN JSAtom JS_ValueToAtomAt(JSContext *ctx, JSValueConst val, const char *file, int line);
#define JS_ValueToAtom(ctx, val) \
    JS_ValueToAtomAt((ctx), (val), __FILE__, __LINE__)

/* object class support */

typedef struct JSPropertyEnum {
    bool is_enumerable;
    JSAtom atom;
} JSPropertyEnum;

typedef struct JSPropertyDescriptor {
    int flags;
    JSValue value;
    JSValue getter;
    JSValue setter;
} JSPropertyDescriptor;

typedef struct JSClassExoticMethods {
    /* Return -1 if exception (can only happen in case of Proxy object),
       false if the property does not exists, true if it exists. If 1 is
       returned, the property descriptor 'desc' is filled if != NULL. */
    int (*get_own_property)(JSContext *ctx, JSPropertyDescriptor *desc,
                             JSValueConst obj, JSAtom prop);
    /* '*ptab' should hold the '*plen' property keys. Return 0 if OK,
       -1 if exception. The 'is_enumerable' field is ignored.
    */
    int (*get_own_property_names)(JSContext *ctx, JSPropertyEnum **ptab,
                                  uint32_t *plen, JSValueConst obj);
    /* return < 0 if exception, or true/false */
    int (*delete_property)(JSContext *ctx, JSValueConst obj, JSAtom prop);
    /* return < 0 if exception or true/false */
    int (*define_own_property)(JSContext *ctx, JSValueConst this_obj,
                               JSAtom prop, JSValueConst val,
                               JSValueConst getter, JSValueConst setter,
                               int flags);
    /* The class's own [[GetPrototypeOf]], for a class whose prototype is computed rather than the link stored in
       the object's shape. Returns an owned Object, JS_NULL, or JS_EXCEPTION. HTML §7.2.3.1 [[GetPrototypeOf]] ( )
       answers OrdinaryGetPrototypeOf of the WindowProxy's [[Window]], the navigable's current active Window (a
       navigation replaces it), and null for a Window the reader may not see; the binding is per flow, so no one
       stored link expresses it.
       It runs none of the page's code, a contract: JS_GetPrototype consults it from C callers with no flow base
       to suspend into. A prototype answer that could reach a getter belongs on the keyed entry's GP_GETPROTO,
       the route a Proxy's `getPrototypeOf` trap takes.
       Such a class's [[SetPrototypeOf]] is ECMAScript §10.4.7.2 SetImmutablePrototype ( obj, proto ):
       JS_SetPrototypeInternal accepts the value this hook answers and refuses every other, which is HTML
       §7.2.3.2 [[SetPrototypeOf]] ( V )'s answer, unless the class declares prototype_slot_settable below. */
    JSValue (*get_prototype)(JSContext *ctx, JSValueConst obj);
    /* A class whose [[GetPrototypeOf]] is computed above but whose [[SetPrototypeOf]] is §10.1.2.1
       OrdinarySetPrototypeOf over the object's own link: JS_SetPrototypeInternal takes the ordinary path, which
       the COW delta captures, and get_prototype reads a link the page wrote back through JS_GetPrototypeSlot. */
    bool prototype_slot_settable;
    /* The following methods can be emulated with the previous ones,
       so they are usually not needed */
    /* return < 0 if exception or true/false */
    int (*has_property)(JSContext *ctx, JSValueConst obj, JSAtom atom);
    JSValue (*get_property)(JSContext *ctx, JSValueConst obj, JSAtom atom,
                            JSValueConst receiver);
    /* return < 0 if exception or true/false */
    int (*set_property)(JSContext *ctx, JSValueConst obj, JSAtom atom,
                        JSValueConst value, JSValueConst receiver, int flags);
    /* THE [[GetOwnProperty]] ABOVE CONSULTS ONLY THIS CLASS'S OWN STATE and can never reach the page's code.
       The accessor walk needs to be told, because it runs the hook FROM C with no flow base to park into: one
       that can reach the page must be routed onto the trampoline instead, and there is no way to tell the two
       apart by looking at the pointer. A class that says nothing is assumed to be the second kind, which is
       the safe direction — it asserts rather than runs. Web IDL's indexed property getter is the first kind
       by construction: an index lookup has no accessors in it. */
    bool get_own_property_no_user_code;
    /* A [[GetOwnProperty]] whose answer for `prop` must rest or fork (a walk charged as work, a question of unknown
       input): the function a [[Get]], [[HasProperty]] or [[GetOwnProperty]] reaching this object calls instead,
       as f(obj, key, receiver, op) with op 0 for [[Get]], 1 for [[HasProperty]] and 2 for [[GetOwnProperty]],
       answering the property's value (true for op 1), or undefined (false) for a miss; JS_UNDEFINED where the key
       asks no such question and get_own_property answers it. Owned. It runs no page code, and it is asked by the
       read opcodes and the keyed entry after the object's own slots missed, never by a C walk. */
    JSValue (*get_own_property_step)(JSContext *ctx, JSValueConst obj, JSAtom prop);
    /* A [[Set]] of `prop` on an object of the class itself (the receiver) whose algorithm must rest: Web IDL §3.9.2
       [[Set]] step 1's indexed or named property setter where it writes the document. The function the keyed entry
       calls instead of §10.1.9 OrdinarySet, as f(undefined, key, value, receiver), its answer ignored; JS_UNDEFINED
       where the interface has no such setter for the key. Owned. It is asked by the write opcodes and the keyed
       entry, never by a C write, which reaches define_own_property. */
    JSValue (*set_property_step)(JSContext *ctx, JSValueConst obj, JSAtom prop);
    /* The JS_PROP_ C/W/E of the data descriptor op 2's hit for `prop` is answered with (Web IDL §3.9.1's, whose
       indexed and named properties can differ). Runs no page code. */
    int (*get_own_property_step_flags)(JSContext *ctx, JSValueConst obj, JSAtom prop);
    /* An [[OwnPropertyKeys]] whose class part is a walk charged as work: the function the keyed entry's
       [[OwnPropertyKeys]] calls instead of get_own_property_names, as f(obj, undefined, undefined, 4), answering an
       Array of the keys get_own_property_names would list; the object's ordinary own keys follow them in the
       answer. JS_UNDEFINED where get_own_property_names answers in place. Owned. Asked by the keyed entry only,
       never by a C walk. */
    JSValue (*get_own_property_names_step)(JSContext *ctx, JSValueConst obj);
    /* An unknown String key's [[Get]] (the keyed entry's GP_KEYDOMAIN) asks each link whether any key its
       [[GetOwnProperty]] answers lies in the key's domain (JSConcolicHooks.key_domain_holds); a class whose keys
       are not its storage answers by one of these two, or the read keeps both arms.
       key_domain answers in place, running no page code and walking no tree: 1 a key it answers lies in the
       domain, 0 none does, -1 the question decides nothing (the read keeps both arms). `*pstand` may be set to
       the object whose storage this one's [[GetOwnProperty]] answers from (HTML §7.2.3.5's W), borrowed.
       key_domain_step answers a step function f(obj, key, undefined, 3) whose answer is true or false, for a
       class whose answer is a walk charged as work. Owned. */
    int (*key_domain)(JSContext *ctx, JSValueConst obj, JSValueConst key, JSValueConst *pstand);
    JSValue (*key_domain_step)(JSContext *ctx, JSValueConst obj);
    /* Whether [[Set]] passes over this class's get_own_property and get_own_property_step: Web IDL §3.9.2 [[Set]]
       step 2 takes a legacy platform object's ownDesc from LegacyPlatformObjectGetOwnProperty(O, P, true), its
       named properties ignored, so a class whose hooks answer only named properties declares it. */
    bool set_ignores_named_properties;
    /* Whether an ordinary lookup walk run from C (OrdinaryGet, OrdinarySetWithOwnDescriptor, OrdinaryHasProperty)
       takes its next link from get_prototype above. A class declares it when its answer is a link whose chain
       ends, as HTML §7.2.3.1's (the Window's own prototype, or null) does. A class whose answer is a fresh value
       per ask declares nothing: that chain has no end a C walk can reach, so the walk keeps the stored link. */
    bool get_prototype_walkable;
    /* THE OBJECT THIS ONE'S KEYED OPERATIONS ARE PERFORMED ON — a class that STANDS IN for another object,
       which is what HTML §7.2.3's same-origin branch makes a WindowProxy: every one of its internal methods
       is `W.[[X]](…)`, so `frame.contentWindow.onunload = f` writes the OTHER document's Window and not the
       stand-in.
       IT EXISTS FOR THE COW DELTA AND FOR NOTHING ELSE, which is why it is one question and not a second
       property protocol beside the four hooks above. Those hooks forward the OPERATION and the delta cannot
       see that they did: cow_capture runs at the head of the write, names the object the write was ADDRESSED
       to, and would record a baseline for the stand-in while the write lands on the object behind it — an
       entry whose unapply then puts that baseline back as a REAL own property of the stand-in, which from
       then on shadows the object it was standing in for, for every flow. So the capture asks the class where
       the write is going, once, at the one place every capture converges on.
       BORROWED (the stand-in holds it, and the delta's entry holds only the object it names). JS_UNINITIALIZED
       = this object stands for itself, which is every class that does not declare this.
       IT IS ASKED PER KEY, because a stand-in need not forward every one: HTML §7.2.3 "The WindowProxy exotic object"'s own surface is
       answered by the WindowProxy itself and only the rest is the Window's, and a capture that forwarded the
       first group would name the wrong object as surely as one that forwarded none. It runs NO PAGE CODE —
       every caller is a capture at the head of a write, so a class that reached the page here would run it
       with no flow base and in the middle of recording a baseline. */
    JSValueConst (*forwarded_object)(JSContext *ctx, JSValueConst obj, JSAtom prop);
    /* THE CLASS'S OWN [[PreventExtensions]] — the one internal method a class could not previously override at
       all, because JS_PreventExtensions consulted the class for nothing and simply cleared `extensible`.
       WHAT NEEDS IT: Web IDL §3.9.5 [[PreventExtensions]] is "return false", full stop — its own note says
       "this keeps legacy platform objects extensible by making [[PreventExtensions]] fail for them" — so
       `Object.freeze(el.classList)` is 7.3.15 SetIntegrityLevel step 2 failing, which Object.freeze and
       Object.seal turn into a TypeError and Reflect.preventExtensions reports. Without the hook the freeze
       SUCCEEDED and the object silently stopped accepting the properties the spec says it always accepts.
       IT IS PER OBJECT AND NOT A FLAG ON THE CLASS, because a class need not be a legacy platform object for
       all of its instances: a CSSRule is one only when it is the `@keyframes` rule that carries the indexed
       getter, and a boolean beside the hooks could not say so.
       Returns 0 to REFUSE (the caller's false), 1 to let the ordinary prevent-extensions proceed, or -1 with an
       exception pending. It runs NO PAGE CODE — every caller reaches it from C. */
    int (*prevent_extensions)(JSContext *ctx, JSValueConst obj);
    /* Whether the hooks above answer from the object's own properties and its class alone, holding nothing about
       the object anywhere else: then an object of the class with no opaque is its class and its own properties,
       which the flow graph writes and rebuilds as a branded object (fg_class_is_brand). */
    bool state_is_own_properties;
} JSClassExoticMethods;

/* A host record's layout: the one statement of what a C record owns, read by everything that frees, marks,
   captures or writes it. The bytes outside the named fields are plain data. `val_off` names the owned JSValue
   slots; `fields` names the owned pointers, each by its kind. A count is a function of the record, because a
   record states some of its lengths through other fields (a pair array is twice its count). The record and every
   pointer it owns come from one allocator: the C allocator (free()), or the runtime's (js_free_rt) where
   `runtime_memory` says so; a layout naming an `allocator` takes the record itself from that one instead, and its
   fields' blocks still from the allocator `runtime_memory` names. */
typedef struct JSRecordLayout JSRecordLayout;
/* A host's own allocator for the records of a layout (JSRecordLayout.allocator): `alloc` answers a zeroed block of
   `n` bytes and never NULL, `release` takes one back. Only the record itself comes from it; the blocks its fields own
   stay the allocator `runtime_memory` names. */
typedef struct JSRecordAllocator {
    void *(*alloc)(size_t n);
    void (*release)(void *p);
} JSRecordAllocator;
typedef enum JSRecordKind {
    JS_REC_CSTR,          /* char *: an owned NUL-terminated string, or NULL */
    JS_REC_POD_ARRAY,     /* an owned array of `count` elements of `elem_size` plain bytes, or NULL */
    JS_REC_CSTR_ARRAY,    /* char **: an owned array of `count` owned strings, or NULL */
    JS_REC_VALUE_ARRAY,   /* JSValue *: an owned array of `count` owned values, or NULL */
    JS_REC_INLINE_ARRAY,  /* an owned array of `count` contiguous records laid out by `sub`, or NULL */
    JS_REC_PTR_ARRAY,     /* an owned array of `count` owned pointers to records laid out by `sub`, or NULL */
    JS_REC_RECORD,        /* an owned pointer to one record laid out by `sub`, or NULL */
    JS_REC_VALUE_IF,      /* JSValue: owned where `count` answers nonzero, and not a value otherwise */
    JS_REC_INTERNED,      /* const char *: a name the runtime interns and owns (JS_InternName), or NULL */
    JS_REC_NULL,          /* a pointer the record holds only before an object owns it, NULL from then on */
    JS_REC_REALM,         /* JSContext *: a realm the record borrows, which outlives it */
    JS_REC_OWNER,         /* JSValue: the object whose record this is, not owned; a class's own layout only */
    JS_REC_BORROWED,      /* a pointer the record borrows, to a target `borrow` names, or NULL */
    JS_REC_CACHE,         /* an owned pointer to state derived from the rest of the record (`cache`), or NULL */
} JSRecordKind;
/* A borrowed pointer's names (JS_REC_BORROWED): `name` answers the target's name, nonzero and (unless
   `process_local`) the same in another process of this build, or 0 for a target with none, which a flow graph
   cannot write. `resolve` answers the
   target a rebuilt record names, or NULL for a name with no target here, which refuses the record; it runs once
   every record of the graph is rebuilt, so it may read values the record holds. Both are given the record that
   holds the field and the field's address in it. A name is never an address: what it resolves to is the
   resolver's own. `process_local` states that a name is a handle of this process only (an agent's own table's),
   so a cross-session write records the field as a `processLocal borrowed` gap. */
typedef struct JSRecordBorrow {
    const char *what;
    uint32_t (*name)(const void *rec, const void *field);
    void *(*resolve)(const void *rec, const void *field, uint32_t name);
    bool process_local;
} JSRecordBorrow;
/* A derived state's statement (JS_REC_CACHE): a flow graph writes only whether it is present, and `rebuild`
   derives a present one again from the rebuilt record before any borrowed pointer resolves (NULL refuses the
   record); `release` frees it. */
typedef struct JSRecordCache {
    void (*release)(JSRuntime *rt, void *cache);
    void *(*rebuild)(const void *rec);
} JSRecordCache;
typedef struct JSRecordField {
    uint16_t off;
    uint8_t kind;                          /* JSRecordKind */
    uint32_t elem_size;                    /* JS_REC_POD_ARRAY's element size; 0 for every other kind */
    uint32_t (*count)(const void *rec);    /* the array kinds' length and JS_REC_VALUE_IF's liveness */
    const JSRecordLayout *sub;             /* the record kinds' element layout */
    const JSRecordBorrow *borrow;          /* JS_REC_BORROWED's names */
    const JSRecordCache *cache;            /* JS_REC_CACHE's derivation */
} JSRecordField;
/* A record family's concrete layouts (JSRecordLayout.variants), for a class whose records differ in shape by a
   field of their own header: `layout` answers a record's concrete layout, by which the runtime releases and
   marks it and a flow graph writes it; `name` answers a concrete layout's name, nonzero and the same in another
   process of this build, which the graph writes before the record; `resolve` answers the concrete layout a name
   rebuilds by, or NULL for none here, which refuses the record. A concrete layout has no variants of its own and
   the family's allocator. */
/* A span of a record's plain bytes holding a process-local pointer or id, named in a cross-session graph by text
   another process of this build reads back to the same target (JSRecordLayout.cross_names). `name` answers the
   text in `*out`, malloc'd, or NULL for none held, and false for a target with no such name, which a survey
   records as a `processLocal borrowed` gap; it allocates nothing in the runtime. `unname` stores the target a
   rebuilt record's name (a string, or null) states, refusing with CHECK a name `name` could not have answered;
   it runs in written order before any borrowed pointer resolves. A cross-session graph writes the names in place
   of the span's bytes and of a process-local borrow at its offset; the in-session form writes the bytes. */
typedef struct JSRecordCrossName {
    uint16_t off, size;
    bool (*name)(const void *rec, const void *field, char **out);
    void (*unname)(JSContext *ctx, void *rec, void *field, JSValueConst name);
} JSRecordCrossName;
typedef struct JSRecordVariants {
    const JSRecordLayout *(*layout)(const void *rec);
    uint32_t (*name)(const JSRecordLayout *variant);
    const JSRecordLayout *(*resolve)(uint32_t name);
} JSRecordVariants;
struct JSRecordLayout {
    size_t size;
    const uint16_t *val_off;
    int n_val;
    const JSRecordField *fields;
    int n_fields;
    size_t (*self_size)(const void *rec);  /* a flexible record's size from its own header; NULL when fixed */
    bool runtime_memory;                   /* the runtime's allocator rather than the C allocator */
    const void *host;                      /* the host's own statement about the layout, NULL for none */
    /* Whether a rebuilt record's plain bytes agree with each other and its fields, which a flow graph read
       checks (they are input); NULL where any bytes are a record. */
    bool (*valid)(const void *rec);
    /* The family's concrete layouts, NULL for a record of one shape; a family states no values or fields of its
       own, and `size` is the header every concrete layout begins with. A class's own layout only. */
    const JSRecordVariants *variants;
    /* A component's index over the class's owners, which the runtime does not hold: told `false` of an owner
       the runtime is about to release, its record still whole, and `true` of an owner a flow graph's read
       rebuilt, once every record of the graph is resolved. It frees and marks nothing and allocates nothing on
       the JS heap. NULL for a class nothing indexes. A class's own layout only. */
    void (*index_owner)(JSValueConst owner, bool present);
    /* The plain-byte spans a cross-session graph writes by name, in the order a read stores them; NULL for a
       layout whose plain bytes name nothing process-local. */
    const JSRecordCrossName *cross_names;
    int n_cross_names;
    /* Where the record itself is allocated and freed, NULL for the allocator `runtime_memory` names. */
    const JSRecordAllocator *allocator;
};

/* The runtime's one copy of `s` (JS_REC_INTERNED), which lives until the runtime is freed; NULL on OOM. */
JS_EXTERN const char *JS_InternName(JSRuntime *rt, const char *s);

typedef void JSClassFinalizer(JSRuntime *rt, JSValueConst val);
typedef void JSClassGCMark(JSRuntime *rt, JSValueConst val,
                           JS_MarkFunc *mark_func);
#define JS_CALL_FLAG_CONSTRUCTOR (1 << 0)
typedef JSValue JSClassCall(JSContext *ctx, JSValueConst func_obj,
                            JSValueConst this_val, int argc,
                            JSValueConst *argv, int flags);

typedef struct JSClassDef {
    const char *class_name; /* pure ASCII only! */
    JSClassFinalizer *finalizer;
    JSClassGCMark *gc_mark;
    /* if call != NULL, the object is a function. If (flags &
       JS_CALL_FLAG_CONSTRUCTOR) != 0, the function is called as a
       constructor. In this case, 'this_val' is new.target. A
       constructor call only happens if the object constructor bit is
       set (see JS_SetConstructorBit()). */
    JSClassCall *call;
    /* XXX: suppress this indirection ? It is here only to save memory
       because only a few classes need these methods */
    /* CONST, because the runtime's own copy of it is (JSClass.exotic) and every read is through a
       `const JSClassExoticMethods *`. Without it a host declaring its table `static const` — which is what a
       table of function pointers that nothing writes should be — discards the qualifier at the JSClassDef,
       and the only ways out are dropping the const or casting it away at every class. */
    const JSClassExoticMethods *exotic;
    /* The layout of the record the object's opaque points at. A class that declares one has no finalizer and
       no gc_mark: the runtime releases and marks the record by it, and frees it. NULL for every other class. */
    const JSRecordLayout *record;
} JSClassDef;

#define JS_EVAL_OPTIONS_VERSION 1

typedef struct JSEvalOptions {
  int version;
  int eval_flags;
  const char *filename;
  int line_num;
  // can add new fields in ABI-compatible manner by incrementing JS_EVAL_OPTIONS_VERSION
} JSEvalOptions;

#define JS_INVALID_CLASS_ID 0
JS_EXTERN JSClassID JS_NewClassID(JSRuntime *rt, JSClassID *pclass_id);
/* Returns the class ID if `v` is an object, otherwise returns JS_INVALID_CLASS_ID. */
JS_EXTERN JSClassID JS_GetClassID(JSValueConst v);
JS_EXTERN int JS_NewClass(JSRuntime *rt, JSClassID class_id, const JSClassDef *class_def);
/* REGISTER A CLASS ID AS A PER-REALM VALUE SLOT RATHER THAN AS A CLASS.
 *
 * A host that wants one store per realm per concept has one already: `ctx->class_proto[id]` is a per-realm
 * JSValue the context creates, grows and frees, reached by JS_GetClassProto/JS_SetClassProto. Minting a class
 * id to USE that slot is therefore the right primitive and not a hack — but the entry it leaves in the class
 * registry is NOT A CLASS, and two of its fields then mean something other than what every reader assumes:
 * its `class_proto` holds a VALUE THAT IS NOT A PROTOTYPE, and its `class_name` is a DESCRIPTION for a heap
 * dump rather than the brand §20.1.3.6 Object.prototype.toString prints. Nothing is ever constructed with it.
 *
 * SO THE KIND IS DECLARED AND NOT INFERRED. There is nothing in a `JSClassDef` to infer it from: a value slot
 * leaves finalizer, gc_mark, call and exotic NULL, and so does every legitimate class that exists only to hold
 * a prototype. A reader that guesses gets a WRONG NAME rather than no name, and a wrong name is an identity
 * failure — two objects under one constraint key make one flow's narrowing refine the other's branch, so arms
 * are LOST rather than duplicated. JS_IntrinsicName is that reader and it passes these entries over.
 *
 * `what` IS THE CLASS NAME and carries that field's contract — see JSClassDef's "pure ASCII only!", which
 * JS_NewClass restates: the bytes are interned raw 8-bit, so a UTF-8 sequence becomes one latin-1 code point
 * per byte and a dump prints mojibake. Returns 0, or -1 as JS_NewClass does. */
JS_EXTERN int JS_NewRealmValueSlotClass(JSRuntime *rt, JSClassID class_id, const char *what);

/* GIVE THE GLOBAL OBJECT A CLASS, so it can have EXOTIC own-property behaviour.
 *
 * HTML §7.2.2.2 "Indexed access on the Window object" makes the global a legacy platform object: `window[0]` names a child navigable without being an
 * own property, and `Object.defineProperty(window, 0, …)` must fail. In this engine exotic behaviour comes from
 * an object's CLASS, and the global is created by JS_NewContext long before any host class is registered — so
 * a host that needs it hands the already-created global the class it registered.
 *
 * THE CLASS MUST OWN NO PER-OBJECT DATA. A finalizer or a gc_mark reads the object's class-specific union,
 * which the global has never filled, so one that owns anything would free or trace garbage; both are rejected
 * here rather than left to crash later. Returns 0, or -1 for an unknown or unsuitable class. */
JS_EXTERN int JS_SetGlobalClass(JSContext *ctx, JSClassID class_id);

/* IS THIS ATOM AN ARRAY INDEX PROPERTY NAME? — ECMAScript's canonical numeric string in 0..2^32-2, which is the
   same thing Web IDL calls a "supported property index" and HTML §7.2.2.2 "Indexed access on the Window object" branches on. An exotic
   [[GetOwnProperty]]/[[DefineOwnProperty]]/[[Delete]] written outside this file has to answer it, and doing so
   from the atom's TEXT would both allocate on a lookup-miss path and re-derive a rule the engine already owns
   ("01" and "1e2" are not indices). Writes *pval on true. */
JS_EXTERN bool JS_AtomIsIndex(JSContext *ctx, uint32_t *pval, JSAtom atom);
/* AN INTERNAL METHOD'S REFUSAL, IN THE CALLER'S OWN MODE — the answer an exotic [[DefineOwnProperty]] or
   [[Set]] must give when the spec says "return false", which is NOT the same observable in every caller.
   Object.defineProperty turns a false into 7.3.8 DefinePropertyOrThrow's TypeError, an assignment turns one
   into 13.15 Assignment Operators' TypeError ONLY IN STRICT CODE, and Reflect.defineProperty /
   Reflect.set / a sloppy assignment report the false as a value. quickjs carries that distinction in `flags`
   (JS_PROP_THROW, JS_PROP_THROW_STRICT) and resolves it against the running frame's strictness — both of
   which are internal, so a hook in another translation unit can see neither and has no way to spell the
   spec's one-word answer. Returns false, or -1 with a TypeError pending. */
JS_EXTERN int JS_RefuseOrThrowTypeError(JSContext *ctx, int flags, const char *msg);
JS_EXTERN bool JS_IsRegisteredClass(JSRuntime *rt, JSClassID class_id);
/* Returns the class name or JS_ATOM_NULL if `id` is not a registered class. Must be freed with JS_FreeAtom. */
JS_EXTERN JSAtom JS_GetClassName(JSRuntime *rt, JSClassID class_id);
/* HOW MANY CLASS IDS THIS RUNTIME HAS HANDED OUT, past the predefined ones — `rt->js_class_id_alloc` less
   JS_CLASS_INIT_COUNT. That counter is incremented at ONE line, inside JS_NewClassID, so it is the one number
   a mint cannot evade however the mint is spelled: a host that keeps its own census of the class ids it was
   told about can bracket a window, difference this across it, and find a mint that skipped the census.
   IT IS NOT JS_IsRegisteredClass, WHICH ANSWERS A DIFFERENT QUESTION. An id minted and never handed to
   JS_NewClass is UNREGISTERED, so probing registration would miss precisely the case a census exists to
   catch, and would also count the predefined classes, which nobody minted.
   IT IS A LIFETIME COUNT AND NEVER A GAUGE: a class id cannot be given back, so this only ever rises and two
   readings of it may be differenced. The bias is removed here rather than left to the caller because
   `rt->js_class_id_alloc` is a biased counter and a caller that forgot the bias would report every runtime as
   having minted the whole predefined table. */
JS_EXTERN uint32_t JS_ClassIDsMinted(JSRuntime *rt);

/* value handling */

static inline JSValue JS_NewBool(JSContext *ctx, bool val)
{
    (void)&ctx;
    return JS_MKVAL(JS_TAG_BOOL, (val != 0));
}

static inline JSValue JS_NewInt32(JSContext *ctx, int32_t val)
{
    (void)&ctx;
    return JS_MKVAL(JS_TAG_INT, val);
}

static inline JSValue JS_NewFloat64(JSContext *ctx, double val)
{
    (void)&ctx;
    return __JS_NewFloat64(val);
}

static inline JSValue JS_NewCatchOffset(JSContext *ctx, int32_t val)
{
    (void)&ctx;
    return JS_MKVAL(JS_TAG_CATCH_OFFSET, val);
}

static inline JSValue JS_NewInt64(JSContext *ctx, int64_t val)
{
    JSValue v;
    if (val >= INT32_MIN && val <= INT32_MAX) {
        v = JS_NewInt32(ctx, (int32_t)val);
    } else {
        v = JS_NewFloat64(ctx, (double)val);
    }
    return v;
}

static inline JSValue JS_NewUint32(JSContext *ctx, uint32_t val)
{
    JSValue v;
    if (val <= INT32_MAX) {
        v = JS_NewInt32(ctx, (int32_t)val);
    } else {
        v = JS_NewFloat64(ctx, (double)val);
    }
    return v;
}

static inline JSValue JS_NewUint64(JSContext *ctx, uint64_t val)
{
    JSValue v;
    if (val <= INT32_MAX) {
        v = JS_NewInt32(ctx, (int32_t)val);
    } else {
        v = JS_NewFloat64(ctx, (double)val);
    }
    return v;
}

JS_EXTERN JSValue JS_NewNumber(JSContext *ctx, double d);
JS_EXTERN JSValue JS_NewBigInt64(JSContext *ctx, int64_t v);
JS_EXTERN JSValue JS_NewBigUint64(JSContext *ctx, uint64_t v);

static inline bool JS_IsNumber(JSValueConst v)
{
    int tag = JS_VALUE_GET_TAG(v);
    return tag == JS_TAG_INT || JS_TAG_IS_FLOAT64(tag);
}

static inline bool JS_IsBigInt(JSValueConst v)
{
    int tag = JS_VALUE_GET_TAG(v);
    return tag == JS_TAG_BIG_INT || tag == JS_TAG_SHORT_BIG_INT;
}

static inline bool JS_IsBool(JSValueConst v)
{
    return JS_VALUE_GET_TAG(v) == JS_TAG_BOOL;
}

static inline bool JS_IsNull(JSValueConst v)
{
    return JS_VALUE_GET_TAG(v) == JS_TAG_NULL;
}

static inline bool JS_IsUndefined(JSValueConst v)
{
    return JS_VALUE_GET_TAG(v) == JS_TAG_UNDEFINED;
}

static inline bool JS_IsException(JSValueConst v)
{
    return JS_VALUE_GET_TAG(v) == JS_TAG_EXCEPTION;
}

static inline bool JS_IsUninitialized(JSValueConst v)
{
    return JS_VALUE_GET_TAG(v) == JS_TAG_UNINITIALIZED;
}

static inline bool JS_IsString(JSValueConst v)
{
    int tag = JS_VALUE_GET_TAG(v);
    return tag == JS_TAG_STRING || tag == JS_TAG_STRING_ROPE;
}

static inline bool JS_IsSymbol(JSValueConst v)
{
    return JS_VALUE_GET_TAG(v) == JS_TAG_SYMBOL;
}

/* Whether `v` is held in a JSObject cell: an object, or an unknown (JS_TAG_CONCOLIC), whose cell is one. */
static inline bool JS_IsObject(JSValueConst v)
{
    int tag = JS_VALUE_GET_TAG(v);

    return tag == JS_TAG_OBJECT || tag == JS_TAG_CONCOLIC;
}

static inline bool JS_IsModule(JSValueConst v)
{
    return JS_VALUE_GET_TAG(v) == JS_TAG_MODULE;
}

JS_EXTERN JSValue JS_Throw(JSContext *ctx, JSValue obj);
JS_EXTERN JSValue JS_GetException(JSContext *ctx);
/* An Error's recorded stack as a string, or undefined. Never invokes an accessor, so it never runs the
   page's Error.prepareStackTrace — use it wherever a HOST prints a diagnostic. */
JS_EXTERN JSValue JS_GetErrorStackString(JSContext *ctx, JSValueConst error);
/* A DOMException's name and message, read from the [[Name]]/[[Message]] internal slots, or undefined for any
   other value. The SAME reason as the stack above: they live behind accessors on DOMException.prototype, so a
   host diagnostic that looks for own properties finds nothing and reports a thrown DOMException — the single
   most common throw in a DOM engine — as an anonymous object. */
JS_EXTERN JSValue JS_GetDOMExceptionName(JSContext *ctx, JSValueConst val);
JS_EXTERN JSValue JS_GetDOMExceptionMessage(JSContext *ctx, JSValueConst val);
JS_EXTERN bool JS_HasException(JSContext *ctx);
JS_EXTERN bool JS_IsError(JSValueConst val);
JS_EXTERN bool JS_IsUncatchableError(JSValueConst val);
JS_EXTERN void JS_SetUncatchableError(JSContext *ctx, JSValueConst val);
JS_EXTERN void JS_ClearUncatchableError(JSContext *ctx, JSValueConst val);
// Shorthand for:
//  JSValue exc = JS_GetException(ctx);
//  JS_ClearUncatchableError(ctx, exc);
//  JS_Throw(ctx, exc);
JS_EXTERN void JS_ResetUncatchableError(JSContext *ctx);
JS_EXTERN JSValue JS_NewError(JSContext *ctx);
JS_EXTERN JSValue JS_PRINTF_FORMAT_ATTR(2, 3) JS_NewEvalError(JSContext *ctx, JS_PRINTF_FORMAT const char *fmt, ...);
JS_EXTERN JSValue JS_PRINTF_FORMAT_ATTR(2, 3) JS_NewInternalError(JSContext *ctx, JS_PRINTF_FORMAT const char *fmt, ...);
JS_EXTERN JSValue JS_PRINTF_FORMAT_ATTR(2, 3) JS_NewPlainError(JSContext *ctx, JS_PRINTF_FORMAT const char *fmt, ...);
JS_EXTERN JSValue JS_PRINTF_FORMAT_ATTR(2, 3) JS_NewRangeError(JSContext *ctx, JS_PRINTF_FORMAT const char *fmt, ...);
JS_EXTERN JSValue JS_PRINTF_FORMAT_ATTR(2, 3) JS_NewReferenceError(JSContext *ctx, JS_PRINTF_FORMAT const char *fmt, ...);
JS_EXTERN JSValue JS_PRINTF_FORMAT_ATTR(2, 3) JS_NewSyntaxError(JSContext *ctx, JS_PRINTF_FORMAT const char *fmt, ...);
JS_EXTERN JSValue JS_PRINTF_FORMAT_ATTR(2, 3) JS_NewTypeError(JSContext *ctx, JS_PRINTF_FORMAT const char *fmt, ...);
JS_EXTERN JSValue JS_PRINTF_FORMAT_ATTR(2, 3) JS_ThrowEvalError(JSContext *ctx, JS_PRINTF_FORMAT const char *fmt, ...);
JS_EXTERN JSValue JS_PRINTF_FORMAT_ATTR(2, 3) JS_ThrowInternalError(JSContext *ctx, JS_PRINTF_FORMAT const char *fmt, ...);
JS_EXTERN JSValue JS_PRINTF_FORMAT_ATTR(2, 3) JS_ThrowPlainError(JSContext *ctx, JS_PRINTF_FORMAT const char *fmt, ...);
JS_EXTERN JSValue JS_PRINTF_FORMAT_ATTR(2, 3) JS_ThrowRangeError(JSContext *ctx, JS_PRINTF_FORMAT const char *fmt, ...);
JS_EXTERN JSValue JS_PRINTF_FORMAT_ATTR(2, 3) JS_ThrowReferenceError(JSContext *ctx, JS_PRINTF_FORMAT const char *fmt, ...);
JS_EXTERN JSValue JS_PRINTF_FORMAT_ATTR(2, 3) JS_ThrowSyntaxError(JSContext *ctx, JS_PRINTF_FORMAT const char *fmt, ...);
JS_EXTERN JSValue JS_PRINTF_FORMAT_ATTR(2, 3) JS_ThrowTypeError(JSContext *ctx, JS_PRINTF_FORMAT const char *fmt, ...);
/* ECMA-262 §6.1.4 The String Type admits up to 2^53 - 1 elements. Chromium follows V8's 64-bit
   String::kMaxLength, 2^29 - 24, and a longer String is a RangeError "Invalid string length" (measured in Chrome
   for Testing 155.0.8059.84: 'a'.repeat(536870888) succeeds, 'a'.repeat(536870889) and 'a'.repeat(536870888) +
   'b' throw), so a page sees that limit here. quickjs.c's JSString holds more. */
#define JS_STRING_LEN_MAX ((1 << 29) - 24)
#define JS_ThrowStringLengthError(ctx) JS_ThrowRangeError(ctx, "Invalid string length")
/* WebAssembly JS API §5.10 Error Objects, the realm's CompileError, LinkError and RuntimeError (NativeError-
   structured): thrown and made like the ones above, and their constructors (0 CompileError, 1 LinkError,
   2 RuntimeError), which the WebAssembly namespace defines. */
JS_EXTERN JSValue JS_PRINTF_FORMAT_ATTR(2, 3) JS_ThrowWasmCompileError(JSContext *ctx, JS_PRINTF_FORMAT const char *fmt, ...);
JS_EXTERN JSValue JS_PRINTF_FORMAT_ATTR(2, 3) JS_ThrowWasmLinkError(JSContext *ctx, JS_PRINTF_FORMAT const char *fmt, ...);
JS_EXTERN JSValue JS_PRINTF_FORMAT_ATTR(2, 3) JS_ThrowWasmRuntimeError(JSContext *ctx, JS_PRINTF_FORMAT const char *fmt, ...);
JS_EXTERN JSValue JS_PRINTF_FORMAT_ATTR(2, 3) JS_NewWasmCompileError(JSContext *ctx, JS_PRINTF_FORMAT const char *fmt, ...);
JS_EXTERN JSValue JS_PRINTF_FORMAT_ATTR(2, 3) JS_NewWasmLinkError(JSContext *ctx, JS_PRINTF_FORMAT const char *fmt, ...);
JS_EXTERN JSValue JS_PRINTF_FORMAT_ATTR(2, 3) JS_NewWasmRuntimeError(JSContext *ctx, JS_PRINTF_FORMAT const char *fmt, ...);
JS_EXTERN JSValue JS_GetWasmErrorConstructor(JSContext *ctx, int kind);
JS_EXTERN JSValue JS_PRINTF_FORMAT_ATTR(3, 4) JS_ThrowDOMException(JSContext *ctx, const char *name, JS_PRINTF_FORMAT const char *fmt, ...);
JS_EXTERN JSValue JS_ThrowOutOfMemory(JSContext *ctx);
JS_EXTERN void JS_FreeValue(JSContext *ctx, JSValue v);
JS_EXTERN void JS_FreeValueRT(JSRuntime *rt, JSValue v);
#define JS_FreeValues(ctx, ...) JS_CALLX_(JS_FreeValue, ctx, JS_COUNT_ARGS(__VA_ARGS__), __VA_ARGS__)
#define JS_FreeValuesRT(rt, ...) JS_CALLX_(JS_FreeValueRT, rt, JS_COUNT_ARGS(__VA_ARGS__), __VA_ARGS__)
JS_EXTERN JSValue JS_DupValue(JSContext *ctx, JSValueConst v);
JS_EXTERN JSValue JS_DupValueRT(JSRuntime *rt, JSValueConst v);
/* §7.1.2 ToBoolean ( arg ) of a value the caller determined: -1 for JS_EXCEPTION. A concolic's cell is an
   object, which this answers `true` for, so over unknown input it decides an arm the value does not; JS_ToBool
   is the spelling every caller uses, and it refuses an unknown at the caller's own site. */
JS_EXTERN int JS_ToBoolKnown(JSContext *ctx, JSValueConst val);
/* The dev form of that refusal: `@WHY` naming the caller's file and line, then abort. */
JS_EXTERN void JS_ToBoolUnknownAt(const char *file, int line);
#define JS_TOBOOL_STR_(x) #x
#define JS_TOBOOL_STR(x) JS_TOBOOL_STR_(x)
/* A per-site record, expanded at the call: a release DFAIL's identity is its literal and file, so the line is
   part of the literal and two callers in one file are two rows. */
#if APICLIENT_DEV
#define JS_TOBOOL_UNKNOWN_SITE() JS_ToBoolUnknownAt(__FILE__, __LINE__)
#else
#include "quickjs-gap.h"
#define JS_TOBOOL_UNKNOWN_SITE() \
    APICLIENT_GAP_REACH("§7.1.2 ToBoolean over unknown external input at this call (line " JS_TOBOOL_STR(__LINE__) \
                        ") answers from the concolic's cell, which decides an arm; route the caller through " \
                        "step_tobool_run, or g_concolic.to_bool where the value is the result")
#endif
#define JS_ToBool(ctx, val) __extension__ ({                                                 \
        JSValueConst js_tobool_v_ = (val);                                                   \
        if (JS_VALUE_GET_TAG(js_tobool_v_) == JS_TAG_CONCOLIC) JS_TOBOOL_UNKNOWN_SITE();     \
        JS_ToBoolKnown((ctx), js_tobool_v_);                                                 \
    })
#define JS_ToBoolean(ctx, val) JS_NewBool((ctx), JS_ToBool((ctx), (val)))
/* THE COERCING SITE'S OWN ADDRESS TRAVELS WITH THE REQUEST, for the SAME reason the converter's and the byte
   consumer's do below and against an abort of the same shape. ECMAScript §7.1.4 ToNumber ( arg ) hands the
   remaining Object case to §7.1.1 ToPrimitive ( input [ , preferredType ] ), and §7.1.1 over UNKNOWN EXTERNAL
   INPUT is the IDENTITY — so an unknown arriving in this family is not a value to convert but a C body
   performing its own §7.1.4 / §7.1.3 ToNumeric ( arg ) where the OPERATOR should have answered at its own
   site, and converting it is an infinite coercion rather than a wrong number.
   The engine asserts that where every spelling converges, in ONE function, which is what makes the assert
   possible at all — but is also exactly why its remedy could not name the SITE it was instructing anyone to
   fix. It fires one frame below every numeric coercion in the engine and the host, so "fix it at that site"
   named an action with no object, over a call-site population far larger than anyone reads by hand. The site
   is known at the one place that knows it, so it is passed from there and the abort names the file:line.
   ONE ABI IN BOTH BUILDS and MACROS RATHER THAN INLINE WRAPPERS, both for the reasons stated in full above
   JS_ToStringAt: a translation unit built with a different APICLIENT_DEV cannot disagree with this one about
   the argument list, and __FILE__/__LINE__ inside a static inline expands at the HEADER, which is the one site
   that is never the answer. A release build simply never reads the two words. */
JS_EXTERN JSValue JS_ToNumberAt(JSContext *ctx, JSValueConst val, const char *file, int line);
#define JS_ToNumber(ctx, val) \
    JS_ToNumberAt((ctx), (val), __FILE__, __LINE__)
JS_EXTERN int JS_ToInt32At(JSContext *ctx, int32_t *pres, JSValueConst val,
                           const char *file, int line);
#define JS_ToInt32(ctx, pres, val) \
    JS_ToInt32At((ctx), (pres), (val), __FILE__, __LINE__)
/* §7.1.9 ToUint32 ( arg ) is §7.1.8 ToInt32 ( arg )'s bit pattern read unsigned, so this is the ONE member of
   the family that stays a FUNCTION. It FORWARDS its caller's site rather than capturing one — this wrapper is
   never the answer — and it is a function so `uint32_t *` keeps being TYPE-CHECKED: the macro form would have
   to spell the cast itself, and a cast in a macro accepts a wrong pointer type silently at every call site. */
static inline int JS_ToUint32At(JSContext *ctx, uint32_t *pres, JSValueConst val,
                                const char *file, int line)
{
    return JS_ToInt32At(ctx, (int32_t*)pres, val, file, line);
}
#define JS_ToUint32(ctx, pres, val) \
    JS_ToUint32At((ctx), (pres), (val), __FILE__, __LINE__)
JS_EXTERN int JS_ToInt64At(JSContext *ctx, int64_t *pres, JSValueConst val,
                           const char *file, int line);
#define JS_ToInt64(ctx, pres, val) \
    JS_ToInt64At((ctx), (pres), (val), __FILE__, __LINE__)
JS_EXTERN int JS_ToIndexAt(JSContext *ctx, uint64_t *plen, JSValueConst val,
                           const char *file, int line);
#define JS_ToIndex(ctx, plen, val) \
    JS_ToIndexAt((ctx), (plen), (val), __FILE__, __LINE__)
JS_EXTERN int JS_ToFloat64At(JSContext *ctx, double *pres, JSValueConst val,
                             const char *file, int line);
#define JS_ToFloat64(ctx, pres, val) \
    JS_ToFloat64At((ctx), (pres), (val), __FILE__, __LINE__)
/* return an exception if 'val' is a Number.
   §7.1.17 ToBigInt64 ( arg ) and §7.1.18 ToBigUint64 ( arg ), whose step 1 is `? ToBigInt(arg)`. They do NOT
   feed the assertion the family above feeds: §7.1.15 ToBigInt ( arg ) reaches §7.1.1 ToPrimitive
   ( input [ , preferredType ] ) directly rather than through §7.1.4 ToNumber ( arg ), so JS_ToNumberHintFree's
   object arm never sees them. They carry a site anyway, against a SECOND assertion of their own, in
   JS_ToBigIntFreeAt's object arm — and it guards a HARDER failure than the numeric one. §7.1.1 over UNKNOWN
   EXTERNAL INPUT is the IDENTITY and §7.1.15's switch re-dispatches on the tag it gets back, so a boundary
   with no assertion here does not return a wrong BigInt: it DOES NOT RETURN, in one C activation, with no
   preempt point and no way for the scheduler to take the thread back. That is why "a site threaded here would
   be read by nothing" — the argument this comment used to make, correctly, while no such assertion existed —
   no longer holds, and it is also why this pair is worth threading before anything else in the family.
   ONE ABI IN BOTH BUILDS and MACROS RATHER THAN INLINE WRAPPERS, for the reasons stated in full above
   JS_ToNumberAt: a translation unit built with a different APICLIENT_DEV cannot disagree with this one about
   the argument list, and __FILE__/__LINE__ inside a static inline expands at the HEADER, which is the one site
   that is never the answer. A release build simply never reads the two words. */
JS_EXTERN int JS_ToBigInt64At(JSContext *ctx, int64_t *pres, JSValueConst val,
                              const char *file, int line);
#define JS_ToBigInt64(ctx, pres, val) \
    JS_ToBigInt64At((ctx), (pres), (val), __FILE__, __LINE__)
/* §7.1.18 is §7.1.17's bit pattern read unsigned, so this is the ONE member of the family that stays a
   FUNCTION, exactly as §7.1.9 ToUint32 ( arg ) is in the numeric family and for the identical reason. It
   FORWARDS its caller's site rather than capturing one — this wrapper is never the answer — and it is a
   function so `uint64_t *` keeps being TYPE-CHECKED: the macro form would have to spell the cast itself, and a
   cast in a macro accepts a wrong pointer type silently at every call site. */
static inline int JS_ToBigUint64At(JSContext *ctx, uint64_t *pres, JSValueConst val,
                                   const char *file, int line)
{
    return JS_ToBigInt64At(ctx, (int64_t *)pres, val, file, line);
}
#define JS_ToBigUint64(ctx, pres, val) \
    JS_ToBigUint64At((ctx), (pres), (val), __FILE__, __LINE__)
/* same as JS_ToInt64() but allow BigInt */
JS_EXTERN int JS_ToInt64ExtAt(JSContext *ctx, int64_t *pres, JSValueConst val,
                              const char *file, int line);
#define JS_ToInt64Ext(ctx, pres, val) \
    JS_ToInt64ExtAt((ctx), (pres), (val), __FILE__, __LINE__)

JS_EXTERN JSValue JS_NewStringLen(JSContext *ctx, const char *str1, size_t len1);
static inline JSValue JS_NewString(JSContext *ctx, const char *str) {
    return JS_NewStringLen(ctx, str, strlen(str));
}
// makes a copy of the input; does not check if the input is valid UTF-16,
// that is the responsibility of the caller
JS_EXTERN JSValue JS_NewStringUTF16(JSContext *ctx, const uint16_t *buf,
                                    size_t len);
JS_EXTERN JSValue JS_NewAtomString(JSContext *ctx, const char *str);
/* THE CONVERTER'S OWN CALL SITE TRAVELS WITH THE REQUEST, for the SAME reason the byte consumer's does below
   and against the SAME abort. §7.1.19 ToString ( arg ) step 9 asserts the remaining case is an Object and step
   10 hands it to §7.1.1 ToPrimitive ( input [ , preferredType ] ), whose step 1.a is GetMethod(input,
   %Symbol.toPrimitive%) and whose §7.1.1.1 OrdinaryToPrimitive ( obj, hint ) step 3 CALLS the page's
   valueOf/toString — page code from a C activation with no flow base, which is a capability this engine does
   not have. The crash that says so used to name only the value's CLASS and the page's innermost frame, and its
   own instruction was "this is a JS_ToString, a JS_ToPropertyKey or a JS_ValueToAtom called straight from C" —
   an instruction with no address in it, over roughly a hundred spellings, which is unfollowable exactly as the
   byte consumer's was before its site travelled. The site is known at the one place that knows it, so it is
   passed from there and the abort names the file:line to route.
   ONE ABI IN BOTH BUILDS and MACROS RATHER THAN INLINE WRAPPERS, both for the reasons the block below states:
   a translation unit built with a different APICLIENT_DEV cannot disagree about the argument list, and
   __FILE__/__LINE__ inside a static inline expands at the HEADER, which is the one site that is never the
   answer. */
JS_EXTERN JSValue JS_ToStringAt(JSContext *ctx, JSValueConst val, const char *file, int line);
#define JS_ToString(ctx, val) \
    JS_ToStringAt((ctx), (val), __FILE__, __LINE__)
JS_EXTERN JSValue JS_ToPropertyKeyAt(JSContext *ctx, JSValueConst val, const char *file, int line);
#define JS_ToPropertyKey(ctx, val) \
    JS_ToPropertyKeyAt((ctx), (val), __FILE__, __LINE__)
/* THE BYTE CONSUMER'S OWN CALL SITE TRAVELS WITH THE REQUEST, because the assertion that fires underneath it
   is about the CALLER and the caller is the one thing the operand cannot name. These entries are ToString
   (ECMAScript §7.1.19 ToString ( arg )) followed by an encoder, and §7.1.19 step 9 asserts the remaining case
   is an Object, step 10 sends it to §7.1.1 ToPrimitive ( input [ , preferredType ] ), and §7.1.1 over UNKNOWN
   EXTERNAL INPUT is the identity — the value is primitive in the page and wears an Object only as a carrier.
   A `const char *` cannot carry a concolic, so there is nothing for this boundary to derive into and no
   coercion it can perform; the consumer has to ask for the unknown's own display shape at ITS site. The abort
   that says so used to name only WHICH value died, and that instruction is unfollowable on its own: an orphan
   drive's argument reads `{orphan<locator>.arg<n>}` at every edge that could have taken it, so the reader was
   sent to search every byte consumer in the tree by hand. The site is known at the one place that knows it, so
   it is passed from there and the abort names the file:line to fix.
   ONE ABI IN BOTH BUILDS: the site is carried whether or not APICLIENT_DEV is set. A translation unit built
   with a different value of it can then never disagree with this one about the argument list — the skew that
   makes two objects read one struct at two sizes and fault in a place neither names. A release build simply
   never reads the two words.
   MACROS, NOT INLINE WRAPPERS: __FILE__/__LINE__ inside a static inline expand at the HEADER, which is the one
   site that is never the answer. */
JS_EXTERN const char *JS_ToCStringLen2At(JSContext *ctx, size_t *plen, JSValueConst val1, bool cesu8,
                                         const char *file, int line);
#define JS_ToCStringLen2(ctx, plen, val1, cesu8) \
    JS_ToCStringLen2At((ctx), (plen), (val1), (cesu8), __FILE__, __LINE__)
#define JS_ToCStringLen(ctx, plen, val1) \
    JS_ToCStringLen2At((ctx), (plen), (val1), 0, __FILE__, __LINE__)
#define JS_ToCString(ctx, val1) \
    JS_ToCStringLen2At((ctx), NULL, (val1), 0, __FILE__, __LINE__)
// returns a utf-16 version of the string in native endianness; the
// string is not nul terminated and can contain unmatched surrogates
// |*plen| is in uint16s, not code points; a surrogate pair such as
// U+D834 U+DF06 has len=2; an unmatched surrogate has len=1
JS_EXTERN const uint16_t *JS_ToCStringLenUTF16At(JSContext *ctx, size_t *plen, JSValueConst val1,
                                                 const char *file, int line);
#define JS_ToCStringLenUTF16(ctx, plen, val1) \
    JS_ToCStringLenUTF16At((ctx), (plen), (val1), __FILE__, __LINE__)
#define JS_ToCStringUTF16(ctx, val1) \
    JS_ToCStringLenUTF16At((ctx), NULL, (val1), __FILE__, __LINE__)
JS_EXTERN void JS_FreeCString(JSContext *ctx, const char *ptr);
/* The bytes a String value's code units occupy in this runtime (its length, doubled for a 16-bit string), read
   off the value without flattening a rope or allocating; 0 for a value that is not a String. A census that
   measures a string by converting it allocates a block as long as the string. */
JS_EXTERN size_t JS_StringStorageBytes(JSValueConst v);
/* A String value's length in code units (ECMAScript §6.1.4 The String Type), read off the value without flattening
   a rope or allocating. The value is a String, which the function asserts. */
JS_EXTERN uint32_t JS_StringUnits(JSValueConst v);
JS_EXTERN void JS_FreeCStringRT(JSRuntime *rt, const char *ptr);
JS_EXTERN void JS_FreeCStringUTF16(JSContext *ctx, const uint16_t *ptr);
JS_EXTERN void JS_FreeCStringRT_UTF16(JSRuntime *rt, const uint16_t *ptr);

JS_EXTERN JSValue JS_NewObjectProtoClass(JSContext *ctx, JSValueConst proto,
                                         JSClassID class_id);
JS_EXTERN JSValue JS_NewObjectClass(JSContext *ctx, JSClassID class_id);
JS_EXTERN JSValue JS_NewObjectProto(JSContext *ctx, JSValueConst proto);
JS_EXTERN JSValue JS_NewObject(JSContext *ctx);
// takes ownership of the values
JS_EXTERN JSValue JS_NewObjectFrom(JSContext *ctx, int count,
                                   const JSAtom *props,
                                   const JSValue *values);
// takes ownership of the values
JS_EXTERN JSValue JS_NewObjectFromStr(JSContext *ctx, int count,
                                      const char **props,
                                      const JSValue *values);
JS_EXTERN JSValue JS_ToObject(JSContext *ctx, JSValueConst val);
/* The HOST printer's tag for a value: 20.1.3.6 without its @@toStringTag Get. Not the spec algorithm — that is
   Object.prototype.toString, which script reaches and which runs the page's code. */
JS_EXTERN JSValue JS_ToObjectString(JSContext *ctx, JSValueConst val);

JS_EXTERN bool JS_IsFunction(JSContext* ctx, JSValueConst val);
/* ECMA-262 §13.5.3 The typeof Operator's result string for a concrete value (owned by the caller). */
JS_EXTERN JSValue JS_TypeOf(JSContext *ctx, JSValueConst val);
JS_EXTERN bool JS_IsAsyncFunction(JSValueConst val);
JS_EXTERN bool JS_IsConstructor(JSContext* ctx, JSValueConst val);
JS_EXTERN bool JS_SetConstructorBit(JSContext *ctx, JSValueConst func_obj, bool val);

JS_EXTERN bool JS_IsRegExp(JSValueConst val);
JS_EXTERN bool JS_IsMap(JSValueConst val);
JS_EXTERN bool JS_IsSet(JSValueConst val);
JS_EXTERN bool JS_IsWeakRef(JSValueConst val);
JS_EXTERN bool JS_IsWeakSet(JSValueConst val);
JS_EXTERN bool JS_IsWeakMap(JSValueConst val);
JS_EXTERN bool JS_IsDataView(JSValueConst val);

JS_EXTERN JSValue JS_NewArray(JSContext *ctx);
/* An Array whose [[Prototype]] is null, for a list the engine keeps and never hands to a page: no read of a hole
   and no write past its end consults the %Array.prototype% a page may have given an accessor or a non-writable
   index. CHECKs allocation; never an exception. */
JS_EXTERN JSValue JS_NewArrayInternal(JSContext *ctx);
// takes ownership of the values
JS_EXTERN JSValue JS_NewArrayFrom(JSContext *ctx, int count,
                                  const JSValue *values);
// reader beware: JS_IsArray used to "punch" through proxies and check
// if the target object is an array but it no longer does; use JS_IsProxy
// and JS_GetProxyTarget instead, and remember that the target itself can
// also be a proxy, ad infinitum
JS_EXTERN bool JS_IsArray(JSValueConst val);

JS_EXTERN bool JS_IsProxy(JSValueConst val);
JS_EXTERN JSValue JS_GetProxyTarget(JSContext *ctx, JSValueConst proxy);
JS_EXTERN JSValue JS_GetProxyHandler(JSContext *ctx, JSValueConst proxy);
JS_EXTERN JSValue JS_NewProxy(JSContext *ctx, JSValueConst target,
                              JSValueConst handler);

JS_EXTERN JSValue JS_NewDate(JSContext *ctx, double epoch_ms);
JS_EXTERN bool JS_IsDate(JSValueConst v);
/* A Date's [[DateValue]] — the READ half of JS_NewDate, and an INTERNAL SLOT rather than a method call. The
   only other route to it from outside is `getTime`/`valueOf`, which are the PAGE's to replace and which are
   step machines here precisely so that no C entry calls one; an algorithm defined over "the time represented by
   input" (HTML §4.10.5.1.7's convert a Date object to a string is the first) means the slot and not the method.
   NaN is a real answer — it is what an invalid Date holds — so the caller tests for it rather than for failure;
   asking this of anything that is not a Date is fatal in dev, since JS_IsDate is how you find out. */
JS_EXTERN double JS_GetDateValue(JSValueConst v);
/* ECMAScript §21.4.1.25 LocalTime ( tv )'s calendar fields, as Date's local getters answer them (§21.4.1.7
   YearFromTime through §21.4.1.16 MillisecondFromTime): for a host algorithm stated "in the user's
   local time zone", so it reads the one system time zone Date reads. `tv` is a finite time value. */
typedef struct JSTimeFields {
    int64_t year;
    int month;     /* 0-11 */
    int date;      /* 1-31 */
    int hours, minutes, seconds, ms;
    int weekday;   /* 0 is Sunday */
} JSTimeFields;
JS_EXTERN void JS_LocalTimeFields(double tv, JSTimeFields *out);

/* THE READER'S OWN CALL SITE TRAVELS WITH THE REQUEST, for the SAME reason the converter's and the byte
   consumer's do above and against the SAME abort. §10.1.8.1 OrdinaryGet ( obj, propertyKey, receiver ) step 7
   is `Return ? Call(getter, receiver)` — the page's function, from a C activation with no flow base under it,
   which is a capability this engine does not have. The read OPCODES route it (tramp_accessor_getter hands the
   getter to the tramp chain as a 0-arg method call); a C caller cannot, so the crash that says so is the only
   thing standing between a getter and a drive-to-completion.
   That crash could name the PROPERTY, the RECEIVER's class and the HOLDER's class, and no address — and these
   four spellings have hundreds of call sites between them, so "route this read" was an instruction with
   nowhere to go, exactly as "route the JS_ToString that did this" was before the converter's site travelled.
   THE SITE IS KNOWN AT THE ONE PLACE THAT KNOWS IT, so it is passed from there.
   ONE ABI IN BOTH BUILDS and MACROS RATHER THAN INLINE WRAPPERS, both for the reasons the converter's block
   states: a translation unit built with a different APICLIENT_DEV cannot disagree about the argument list, and
   __FILE__/__LINE__ inside a static inline expands at the HEADER, which is the one site that is never the
   answer. Each spelling carries its OWN site rather than forwarding through the next: the three below all end
   in JS_GetPropertyAt, and a site captured there would name quickjs.c for every one of them. */
JS_EXTERN JSValue JS_GetPropertyAt(JSContext *ctx, JSValueConst this_obj, JSAtom prop,
                                   const char *file, int line);
#define JS_GetProperty(ctx, this_obj, prop) \
    JS_GetPropertyAt((ctx), (this_obj), (prop), __FILE__, __LINE__)
JS_EXTERN JSValue JS_GetPropertyUint32At(JSContext *ctx, JSValueConst this_obj,
                                         uint32_t idx, const char *file, int line);
#define JS_GetPropertyUint32(ctx, this_obj, idx) \
    JS_GetPropertyUint32At((ctx), (this_obj), (idx), __FILE__, __LINE__)
JS_EXTERN JSValue JS_GetPropertyInt64At(JSContext *ctx, JSValueConst this_obj,
                                        int64_t idx, const char *file, int line);
#define JS_GetPropertyInt64(ctx, this_obj, idx) \
    JS_GetPropertyInt64At((ctx), (this_obj), (idx), __FILE__, __LINE__)
JS_EXTERN JSValue JS_GetPropertyStrAt(JSContext *ctx, JSValueConst this_obj,
                                      const char *prop, const char *file, int line);
#define JS_GetPropertyStr(ctx, this_obj, prop) \
    JS_GetPropertyStrAt((ctx), (this_obj), (prop), __FILE__, __LINE__)

/* The writer's call site travels with the request for the reader's reason above: §10.1.9.2
   OrdinarySetWithOwnDescriptor step 6 calls the page's setter, and a Proxy's [[Set]] its trap, neither of which a
   C activation can run, so the abort that says so names the C writer's file:line. Each spelling carries its own
   site. */
JS_EXTERN int JS_SetPropertyAt(JSContext *ctx, JSValueConst this_obj, JSAtom prop, JSValue val,
                               const char *file, int line);
#define JS_SetProperty(ctx, this_obj, prop, val) \
    JS_SetPropertyAt((ctx), (this_obj), (prop), (val), __FILE__, __LINE__)
JS_EXTERN int JS_SetPropertyUint32At(JSContext *ctx, JSValueConst this_obj, uint32_t idx, JSValue val,
                                     const char *file, int line);
#define JS_SetPropertyUint32(ctx, this_obj, idx, val) \
    JS_SetPropertyUint32At((ctx), (this_obj), (idx), (val), __FILE__, __LINE__)
JS_EXTERN int JS_SetPropertyInt64At(JSContext *ctx, JSValueConst this_obj, int64_t idx, JSValue val,
                                    const char *file, int line);
#define JS_SetPropertyInt64(ctx, this_obj, idx, val) \
    JS_SetPropertyInt64At((ctx), (this_obj), (idx), (val), __FILE__, __LINE__)
JS_EXTERN int JS_SetPropertyStrAt(JSContext *ctx, JSValueConst this_obj, const char *prop, JSValue val,
                                  const char *file, int line);
#define JS_SetPropertyStr(ctx, this_obj, prop, val) \
    JS_SetPropertyStrAt((ctx), (this_obj), (prop), (val), __FILE__, __LINE__)
JS_EXTERN int JS_HasProperty(JSContext *ctx, JSValueConst this_obj, JSAtom prop);
JS_EXTERN int JS_IsExtensible(JSContext *ctx, JSValueConst obj);
JS_EXTERN int JS_PreventExtensions(JSContext *ctx, JSValueConst obj);
JS_EXTERN int JS_DeleteProperty(JSContext *ctx, JSValueConst obj, JSAtom prop, int flags);
JS_EXTERN int JS_SetPrototype(JSContext *ctx, JSValueConst obj, JSValueConst proto_val);
JS_EXTERN JSValue JS_GetPrototype(JSContext *ctx, JSValueConst val);
/* The object's own stored prototype link (a new reference, or JS_NULL), never a class's computed answer: what a
   get_prototype hook of a prototype_slot_settable class reads to learn what the page set. */
JS_EXTERN JSValue JS_GetPrototypeSlot(JSContext *ctx, JSValueConst obj);
/* Web IDL §3.9.7 named property visibility algorithm step 4: 1 when a prototype of `obj` has an own property
   `atom`, 0 when none does, -1 when a link answers by its own internal methods and must be asked in spec order. */
JS_EXTERN int JS_PrototypeChainHasOwnProperty(JSContext *ctx, JSValueConst obj, JSAtom atom);
JS_EXTERN int JS_GetLength(JSContext *ctx, JSValueConst obj, int64_t *pres);
JS_EXTERN int JS_SetLength(JSContext *ctx, JSValueConst obj, int64_t len);

#define JS_GPN_STRING_MASK  (1 << 0)
#define JS_GPN_SYMBOL_MASK  (1 << 1)
#define JS_GPN_PRIVATE_MASK (1 << 2)
/* only include the enumerable properties */
#define JS_GPN_ENUM_ONLY    (1 << 4)
/* set theJSPropertyEnum.is_enumerable field */
#define JS_GPN_SET_ENUM     (1 << 5)
/* only the ordinary own keys: no class's get_own_property_names (a get_own_property_names_step answered them) */
#define JS_GPN_NO_EXOTIC    (1 << 6)

JS_EXTERN int JS_GetOwnPropertyNames(JSContext *ctx, JSPropertyEnum **ptab,
                                     uint32_t *plen, JSValueConst obj,
                                     int flags);
/* The COW delta's own-property read: the SLOT's whole state, as a §6.2.6 PROPERTY DESCRIPTOR — {[[Value]],
   [[Writable]]} XOR {[[Get]],[[Set]]}, both carrying [[Enumerable]] and [[Configurable]]. It is one record and
   not a value plus a side-flag because the spec makes it one: the accessor bit in `flags` IS the kind field, so
   there is no second spelling of "which shape is this slot in" to drift from the first.
   NOT [[GetOwnProperty]] — it asserts that no Proxy is reachable, because a delta is swapped by the scheduler
   and a trap would run the page's code mid-context-switch. An ACCESSOR is answered rather than refused: the
   getter and setter are handed over as function OBJECTS, exactly as they are handed to
   Object.getOwnPropertyDescriptor, and neither is ever called by the read or by the restore. A class's exotic
   [[GetOwnProperty]] hook is never asked: what it composes (a named or indexed property) is not storage.
   1 = own property (*pd owned), 0 = absent, -1 = threw. */
JS_EXTERN int JS_GetOwnSlotDesc(JSContext *ctx, JSPropertyDescriptor *pd, JSValueConst obj, JSAtom prop);
/* Whether `obj`'s class composes [[GetOwnProperty]] in an exotic hook (a Proxy's trap excepted): the population
   whose hook the read above never asks. */
JS_EXTERN bool JS_ClassComposesOwnProperty(JSContext *ctx, JSValueConst obj);
/* Its VALUE projection, for a component reading a slot IT created (an idl_slots record, a listener map, a key
   path's next step). An accessor is refused on this side — a component's own internal slot is one nothing else
   can define, so an accessor there says the read landed on an object that is not the one it named. A Proxy
   holds no slot under a private name (JS_NewPrivateSymbol) and answers 0 for one.
   1 = own data property (*pval owned), 0 = absent, -1 = threw. */
JS_EXTERN int JS_GetOwnSlot(JSContext *ctx, JSValue *pval, JSValueConst obj, JSAtom prop);
/* [[GetOwnProperty]] — the INTERNAL METHOD, performed from C by a class that stands in for another object.
   HTML §7.2.3.5 step 3's `OrdinaryGetOwnProperty(W, P)` is the caller it exists for: a WindowProxy answering
   its own [[GetOwnProperty]] hook has to perform the Window's, and the Window is a legacy platform object
   whose own hook answers `window[0]`.
   IT IS NOT JS_GetOwnSlotDesc, and the difference is not a nicety: that one reads STORAGE, so a `let` binding
   in TDZ answers with an uninitialised value where the internal method throws its ReferenceError — right for
   a delta putting a slot back, wrong for a forward that owes the operation.
   IT ASSERTS THAT IT RUNS NONE OF THE PAGE'S CODE, at the CLASS rather than at the caller: an object with no
   exotic hook answers out of its own shape, one whose class declares get_own_property_no_user_code answers out
   of its own state, and a Proxy — whose every own-property query is the `getOwnPropertyDescriptor` trap —
   aborts here rather than running a trap in a C activation with no flow base to park it on.
   1 = own property (*desc filled and OWNED when desc != NULL), 0 = absent, -1 = threw. */
JS_EXTERN int JS_GetOwnPropertyNoUserCode(JSContext *ctx, JSPropertyDescriptor *desc,
                                          JSValueConst obj, JSAtom prop);
/* Its WRITE twin: the SLOT's whole state put back, attributes included. NOT [[Set]] — no prototype walk, no
   setter, no `writable` and no `extensible`; and NOT [[DefineOwnProperty]] either, which is the trap this
   signature exists to avoid: 10.1.6.3 step 4 refuses every change to a NON-CONFIGURABLE slot, and a slot the
   flow made non-configurable is exactly the slot a restore has to widen back. Every one of those refuses by
   THROWING with no flow base to run the exception on, so this writes STORAGE — the shape's flag word and the
   property's union. Mirrors every kind the read answers (data, accessor and the conversion in either direction,
   VARREF, AUTOINIT, dense element, the array `length` pair) and CANNOT FAIL — a typed-array element and an
   allocation failure both abort at the origin, so there is no status a caller could default.
   Consumes the descriptor's values (and clears them). */
JS_EXTERN void JS_SetOwnSlotDesc(JSContext *ctx, JSValueConst obj, JSAtom prop, JSPropertyDescriptor *pd);
/* And its REMOVAL: the slot taken out, whatever its attributes. 10.1.10.1 OrdinaryDelete returns false for a
   non-configurable slot and hands an exotic object its own handler; a swap asks neither, because the slot it is
   removing is one the running flow CREATED and `Object.defineProperty(o,"x",{value:1})` — whose C/W/E all
   default to false — is the commonest way a flow creates one. CANNOT FAIL, for the same reason the write
   cannot. */
JS_EXTERN void JS_DeleteOwnSlot(JSContext *ctx, JSValueConst obj, JSAtom prop);
/* THE BUFFER'S BYTES, READ — the byte twin of the slot read above, and the reason it is a separate call rather
   than one more kind of slot is JSTimeTravelHooks.buf_state's: a view's element is not what the page wrote, the
   storage is. `obj` is the ArrayBuffer/SharedArrayBuffer OBJECT.
   It takes no JSContext and cannot throw, for the same reason JS_GetOwnSlotDesc cannot: its callers run where
   there is no flow base to receive an exception. It answers NULL with *plen 0 for a DETACHED buffer — a positive
   statement, not a failure: a detached buffer holds no bytes, so there is nothing a flow could have changed.
   THERE IS NO WRITE TWIN, and that is the shape of the fact rather than an omission: putting bytes back is only
   half of putting a buffer back, because a flow that RESIZED, TRANSFERRED or DETACHED it moved the storage those
   bytes live in. Both halves are one blob — JS_BufferStateSave below. */
JS_EXTERN const uint8_t *JS_GetBufferBytes(JSValueConst obj, uint32_t *plen);
JS_EXTERN void JS_FreePropertyEnum(JSContext *ctx, JSPropertyEnum *tab,
                                   uint32_t len);

JS_EXTERN JSValue JS_Call(JSContext *ctx, JSValueConst func_obj,
                          JSValueConst this_obj, int argc, JSValueConst *argv);
JS_EXTERN JSValue JS_Invoke(JSContext *ctx, JSValueConst this_val, JSAtom atom,
                            int argc, JSValueConst *argv);
JS_EXTERN JSValue JS_CallConstructor(JSContext *ctx, JSValueConst func_obj,
                                     int argc, JSValueConst *argv);
JS_EXTERN JSValue JS_CallConstructor2(JSContext *ctx, JSValueConst func_obj,
                                      JSValueConst new_target,
                                      int argc, JSValueConst *argv);
/* Try to detect if the input is a module. Returns true if parsing the input
 * as a module produces no syntax errors. It's a naive approach that is not
 * wholly infallible: non-strict classic scripts may _parse_ okay as a module
 * but not _execute_ as one (different runtime semantics.) Use with caution.
 * |input| can be either ASCII or UTF-8 encoded source code.
 * Returns false if QuickJS was built with -DQJS_DISABLE_PARSER.
 */
JS_EXTERN bool JS_DetectModule(const char *input, size_t input_len);
/* 'input' must be zero terminated i.e. input[input_len] = '\0'. */
JS_EXTERN JSValue JS_Eval(JSContext *ctx, const char *input, size_t input_len,
                          const char *filename, int eval_flags);
JS_EXTERN JSValue JS_Eval2(JSContext *ctx, const char *input, size_t input_len,
                           JSEvalOptions *options);
JS_EXTERN JSValue JS_EvalThis(JSContext *ctx, JSValueConst this_obj,
                              const char *input, size_t input_len,
                              const char *filename, int eval_flags);
JS_EXTERN JSValue JS_EvalThis2(JSContext *ctx, JSValueConst this_obj,
                              const char *input, size_t input_len,
                              JSEvalOptions *options);
JS_EXTERN JSValue JS_GetGlobalObject(JSContext *ctx);
/* ECMAScript §9.1.1.4's [[GlobalThisValue]] of this realm: the global object unless the host supplied another
   (HTML §7.2.3's WindowProxy). JS_IsGlobalReceiver answers whether `v` is either of the two, which is what a
   test meaning "this read or write is addressed to the global" asks. */
JS_EXTERN JSValue JS_GetGlobalThisValue(JSContext *ctx);
JS_EXTERN void JS_SetGlobalThisValue(JSContext *ctx, JSValue this_value);
JS_EXTERN bool JS_IsGlobalReceiver(JSContext *ctx, JSValueConst v);
JS_EXTERN int JS_DefineProperty(JSContext *ctx, JSValueConst this_obj,
                                JSAtom prop, JSValueConst val,
                                JSValueConst getter, JSValueConst setter,
                                int flags);
JS_EXTERN int JS_DefinePropertyValue(JSContext *ctx, JSValueConst this_obj,
                                     JSAtom prop, JSValue val, int flags);
JS_EXTERN int JS_DefinePropertyValueUint32(JSContext *ctx, JSValueConst this_obj,
                                           uint32_t idx, JSValue val, int flags);
JS_EXTERN int JS_DefinePropertyValueStr(JSContext *ctx, JSValueConst this_obj,
                                        const char *prop, JSValue val, int flags);
JS_EXTERN int JS_DefinePropertyGetSet(JSContext *ctx, JSValueConst this_obj,
                                      JSAtom prop, JSValue getter, JSValue setter,
                                      int flags);
/* Only supported for custom classes, returns 0 on success < 0 otherwise. */
JS_EXTERN int JS_SetOpaque(JSValueConst obj, void *opaque);
JS_EXTERN void *JS_GetOpaque(JSValueConst obj, JSClassID class_id);
JS_EXTERN void *JS_GetOpaque2(JSContext *ctx, JSValueConst obj, JSClassID class_id);
JS_EXTERN void *JS_GetAnyOpaque(JSValueConst obj, JSClassID *class_id);

/* 'buf' must be zero terminated i.e. buf[buf_len] = '\0'. The parse runs to its end inside the call, so it is
   for the host's time between two scheduler steps; called from inside an activation it DFAILs. A platform parse of
   the page's input calls %JSON.parse% as a request from its step machine instead. */
JS_EXTERN JSValue JS_ParseJSON(JSContext *ctx, const char *buf, size_t buf_len,
                               const char *filename);
/* JS_ParseJSON for the host's record of an engine struct that no page value is (a reply): the root object has a
   null prototype, so a field the record lacks is absent to a [[Get]] rather than read through the page's
   Object.prototype. Its nested values are ordinary objects and arrays. */
JS_EXTERN JSValue JS_ParseJSONHostRecord(JSContext *ctx, const char *buf, size_t buf_len,
                                         const char *filename);
/* The same parse, at any time, for text the engine or its host composed and reads back as a record of its own
   (a delivery the solver composed, an Intl host answer) or that the solver reads to describe a request or a
   reply, never for a value the page receives. */
JS_EXTERN JSValue JS_ParseJSONRecord(JSContext *ctx, const char *buf, size_t buf_len,
                                     const char *filename);
/* JS_JSONStringify is DELETED. Serialization runs the page's code — toJSON, the replacer, every element and
   member read, and a Proxy's ownKeys/getOwnPropertyDescriptor traps — so it is a step machine reached through
   the flow machinery, and a C entry beside it would be a second implementation of the same algorithm. */
/* ECMAScript §25.5.4.3 QuoteJSONString ( value ): the JSON String literal JSON.stringify writes for the String
   `value`, through the serializer's own quoting. Runs no page code. Returns a String, or an exception on OOM. */
JS_EXTERN JSValue JS_QuoteJSONString(JSContext *ctx, JSValueConst value);

typedef void JSFreeArrayBufferDataFunc(JSRuntime *rt, void *opaque, void *ptr);
JS_EXTERN JSValue JS_NewArrayBuffer(JSContext *ctx, uint8_t *buf, size_t len,
                                    JSFreeArrayBufferDataFunc *free_func, void *opaque,
                                    bool is_shared);
JS_EXTERN JSValue JS_NewArrayBufferCopy(JSContext *ctx, const uint8_t *buf, size_t len);
JS_EXTERN void JS_DetachArrayBuffer(JSContext *ctx, JSValueConst obj);
JS_EXTERN uint8_t *JS_GetArrayBuffer(JSContext *ctx, size_t *psize, JSValueConst obj);
JS_EXTERN bool JS_IsArrayBuffer(JSValueConst obj);
// returns true or false if obj is an ArrayBuffer, -1 otherwise
JS_EXTERN int JS_IsImmutableArrayBuffer(JSValueConst obj);
// returns 0 if obj is an ArrayBuffer, -1 otherwise
JS_EXTERN int JS_SetImmutableArrayBuffer(JSValueConst obj, bool immutable);
JS_EXTERN uint8_t *JS_GetUint8Array(JSContext *ctx, size_t *psize, JSValueConst obj);

typedef enum JSTypedArrayEnum {
    JS_TYPED_ARRAY_UINT8C = 0,
    JS_TYPED_ARRAY_INT8,
    JS_TYPED_ARRAY_UINT8,
    JS_TYPED_ARRAY_INT16,
    JS_TYPED_ARRAY_UINT16,
    JS_TYPED_ARRAY_INT32,
    JS_TYPED_ARRAY_UINT32,
    JS_TYPED_ARRAY_BIG_INT64,
    JS_TYPED_ARRAY_BIG_UINT64,
    JS_TYPED_ARRAY_FLOAT16,
    JS_TYPED_ARRAY_FLOAT32,
    JS_TYPED_ARRAY_FLOAT64,
} JSTypedArrayEnum;

JS_EXTERN JSValue JS_NewTypedArray(JSContext *ctx, int argc, JSValueConst *argv,
                                   JSTypedArrayEnum array_type);
JS_EXTERN JSValue JS_GetTypedArrayBuffer(JSContext *ctx, JSValueConst obj,
                                         size_t *pbyte_offset,
                                         size_t *pbyte_length,
                                         size_t *pbytes_per_element);
JS_EXTERN JSValue JS_NewUint8Array(JSContext *ctx, uint8_t *buf, size_t len,
                                   JSFreeArrayBufferDataFunc *free_func, void *opaque,
                                   bool is_shared);
/* returns -1 if not a typed array otherwise return a JSTypedArrayEnum value */
JS_EXTERN int JS_GetTypedArrayType(JSValueConst obj);
JS_EXTERN JSValue JS_NewUint8ArrayCopy(JSContext *ctx, const uint8_t *buf, size_t len);
/* A new SharedArrayBuffer in `ctx`'s realm over the Shared Data Block `sab` views, as HTML §2.7.5
   StructuredDeserialize builds one in its target realm; both must be of one runtime, which one agent cluster's
   agents are. */
JS_EXTERN JSValue JS_NewSharedArrayBufferView(JSContext *ctx, JSValueConst sab);

typedef enum JSPromiseStateEnum {
    // argument to JS_PromiseState() was not in fact a promise
    JS_PROMISE_NOT_A_PROMISE = -1,
    JS_PROMISE_PENDING       =  0,
    JS_PROMISE_FULFILLED,
    JS_PROMISE_REJECTED,
} JSPromiseStateEnum;

JS_EXTERN JSValue JS_NewPromiseCapability(JSContext *ctx, JSValue *resolving_funcs);
/* A callable that, called with no arguments, calls `func` with `this_val` and `argv` (10.4.1.1 [[Call]] of a
   bound function exotic object). For a host that must invoke a Web IDL callback with a variadic argument list
   through a fixed request buffer: the object is never handed to the page, so 10.4.1.3's observable steps (the
   prototype read, `length`, `name`) are not performed. OWNED. */
JS_EXTERN JSValue JS_NewBoundCall(JSContext *ctx, JSValueConst func, JSValueConst this_val, int argc,
                                  JSValueConst *argv);

/* SET [[PromiseIsHandled]] WITHOUT ATTACHING A REACTION — a spec step several web specs perform verbatim.
   Streams §5.3's EnsureReadyPromiseRejected replaces an already-settled `ready` with a promise REJECTED at
   birth and immediately marks it handled, because the writer may never be read again and the rejection is the
   stream's own bookkeeping rather than an error the page failed to catch. Without this the only way to set the
   flag is to attach a reaction, which is a different, observable operation: it queues a job. */
JS_EXTERN void JS_MarkPromiseHandled(JSContext *ctx, JSValueConst promise);

/* READ [[PromiseIsHandled]]. The write above has no reader, and the spec steps that need one read the flag at a
   DIFFERENT TIME from the one that set it, which is why attaching a reaction cannot answer the question.
   HTML §8.1.4.7 Unhandled promise rejections step 4.1.1 re-checks it inside the task its checkpoint queued, so
   a promise that got a handler between the two is not reported; step 4.1.4 checks it AGAIN after the
   `unhandledrejection` listeners have run, to decide whether the promise joins that global's outstanding
   rejected promises weak set.
   NOT THE TRACKER'S `is_handled` ARGUMENT. That one names the EDGE the host is being told about, and it arrives
   BEFORE the flag is written — a host reading this inside the tracker's handle arm reads `false`. Do not use
   one to stand in for the other.
   ITS ARGUMENT IS A PROMISE: [[PromiseIsHandled]] is a slot only a promise has, so a non-promise is a caller
   error rather than a value with a false answer, and it aborts rather than answering. */
JS_EXTERN bool JS_IsPromiseHandled(JSContext *ctx, JSValueConst promise);
/* Whether settling through the resolving function `fn` would run a reaction: its promise is pending and holds a
   reaction on either list (ECMA-262 §27.5.5.4.1 PerformPromiseThen appends one while pending; §27.5.1.8
   TriggerPromiseReactions runs them at settlement). False once the pair has fired. `fn` must be one half of a
   §27.5.1.3 CreateResolvingFunctions pair. Runs no page code. */
JS_EXTERN bool JS_ResolvingFunctionHasReaction(JSContext *ctx, JSValueConst fn);

/* CALL `func(value)` AS A CALL-ROOT FLOW — the base a promise reaction runs on — rather than as a C activation.
   A trusted-host reply is delivered by calling something, and JS_Call from the host's pump has no flow base, so
   a page's `then` getter or a loop inside its handler drives to completion there. Every host delivery uses this.
   0 = done, -1 = it threw (the exception is live). */
JS_EXTERN int JS_CallAsFlow(JSContext *ctx, JSValueConst func, JSValueConst value);

/* ATTACH REACTIONS THE WAY THE SPEC DOES — PerformPromiseThen, which does NOT read `then` off the promise. A
   host component reacting to a promise it did not create had only `.then`, and a page that replaces
   Promise.prototype.then must not thereby change what a spec algorithm does. Returns the reactions' capability
   promise; either handler may be JS_UNDEFINED. */
JS_EXTERN JSValue JS_PerformPromiseThen(JSContext *ctx, JSValueConst promise, JSValueConst on_fulfilled,
                                        JSValueConst on_rejected);
/* ECMA-262 §9.5.4 HostEnqueueGenericJob ( job, realm ) and §9.5.6 HostEnqueueTimeoutJob ( timeoutJob, realm,
   milliseconds ): the host queues `job`, a function to call with no arguments, in `realm`'s agent, the second
   after at least `milliseconds` of the host's time. Required before any Atomics.wait or waitAsync waits.
   `now` is the host's current time in milliseconds, which a blocking waiter's [[TimeoutTime]] is on; a host
   none of whose agents can block leaves it NULL. */
typedef struct JSHostJobHooks {
    void (*enqueue_generic)(JSContext *realm, JSValueConst job, void *opaque);
    void (*enqueue_timeout)(JSContext *realm, JSValueConst job, double milliseconds, void *opaque);
    double (*now)(JSContext *realm, void *opaque);
    void *opaque;
} JSHostJobHooks;
JS_EXTERN void JS_SetHostJobHooks(JSRuntime *rt, const JSHostJobHooks *hooks);
/* After JS_FlowResume or JS_ResumeParkedFlow parks a flow: the suspension record its agent suspended on (an
   Atomics.wait's Waiter Record, §25.4.3.11 SuspendThisAgent, or a host machine's own), or JS_UNDEFINED when the
   park was not a suspension. Owned. The host resumes that flow only once JS_SuspensionWoken answers true;
   resuming it earlier suspends it again. Once its clock reaches JS_SuspensionTimeoutTime (+Infinity for none)
   the host wakes it with JS_TimeOutSuspension. A host machine suspends on a record from JS_NewSuspension
   (quickjs-step.h's step_suspend_run) and wakes it otherwise with JS_WakeSuspension. */
JS_EXTERN JSValue JS_TakeSuspension(JSRuntime *rt);
JS_EXTERN bool JS_SuspensionWoken(JSContext *ctx, JSValueConst rec);
JS_EXTERN double JS_SuspensionTimeoutTime(JSContext *ctx, JSValueConst rec);
JS_EXTERN void JS_TimeOutSuspension(JSContext *ctx, JSValueConst rec);
JS_EXTERN JSValue JS_NewSuspension(JSContext *ctx, double timeout_time);
JS_EXTERN void JS_WakeSuspension(JSContext *ctx, JSValueConst rec);
JS_EXTERN JSPromiseStateEnum JS_PromiseState(JSContext *ctx,
                                             JSValueConst promise);
JS_EXTERN JSValue JS_PromiseResult(JSContext *ctx, JSValueConst promise);
JS_EXTERN bool JS_IsPromise(JSValueConst val);
/* A promise already settled with `value`, for an embedder with a completion and no capability to hand it to.
   NARROWED IN THIS FORK, AND THE NARROWING IS THE WHOLE OF WHAT AN EMBEDDER MUST KNOW: a rejection takes any
   value, and a resolution takes any value that is NOT an Object. A resolution WITH one is refused, because
   27.5.4.7.1 PromiseResolve step 1.a reads `constructor` off a promise and 27.5.1.3 step 2.f reads `then` off a
   thenable — the page's code either way, and a C activation has no flow base to run it on. An embedder holding
   an object settles it from a step machine through the flow instead; there is no C route and refusing is how
   that stays true. */
JS_EXTERN JSValue JS_NewSettledPromise(JSContext *ctx, bool is_reject, JSValueConst value);
/* Settles a capability JS_NewPromiseCapability minted, through its own resolving function `fn` (either half),
   with `value`: ECMAScript §27.5.1.3 CreateResolvingFunctions' steps that run no page code. The same narrowing as
   JS_NewSettledPromise: a resolution that is an Object is refused. Returns -1 with an exception pending, else 0. */
JS_EXTERN int JS_SettleCapability(JSContext *ctx, JSValueConst fn, JSValueConst value);

JS_EXTERN JSValue JS_NewSymbol(JSContext *ctx, const char *description, bool is_global);
/* A key for an embedder's internal slot: ECMAScript §6.1.7.2 Object Internal Methods and Internal Slots, "Internal
   slots are not object properties and they are not inherited", and Web IDL §3.8's platform objects hold their state
   in such slots. The key is a §6.2.12 Private Name, which §10.1.11.1 OrdinaryOwnPropertyKeys never lists, so no
   reflection names it; the caller keeps the value away from script, since script holding it could use it as a
   key. A property under it is an ordinary shape slot, captured by the COW delta and the flow graph as any other. */
JS_EXTERN JSValue JS_NewPrivateSymbol(JSContext *ctx, const char *description);
/* The same key as an atom the caller owns (JS_FreeAtom), JS_ATOM_NULL on OOM. */
JS_EXTERN JSAtom JS_NewPrivateAtom(JSContext *ctx, const char *description);

typedef enum JSPromiseHookType {
    JS_PROMISE_HOOK_INIT,     // emitted when a new promise is created
    JS_PROMISE_HOOK_BEFORE,   // runs right before promise.then is invoked
    JS_PROMISE_HOOK_AFTER,    // runs right after promise.then is invoked
    JS_PROMISE_HOOK_RESOLVE,  // not emitted for rejected promises
} JSPromiseHookType;

// parent_promise is only passed in when type == JS_PROMISE_HOOK_INIT and
// is then either a promise object or JS_UNDEFINED if the new promise does
// not have a parent promise; only promises created with promise.then have
// a parent promise
typedef void JSPromiseHook(JSContext *ctx, JSPromiseHookType type,
                           JSValueConst promise, JSValueConst parent_promise,
                           void *opaque);
/* THE NAME OF ONE QUEUED CALLBACK, and the whole reason the two entries below answer rather than return void.
   HTML has TASK TRACKERS — §4.11.1's details, §4.11.4's dialog and §6.12's popover each hold one, and each
   says "remove element's <x> toggle task tracker's task from its task queue" so that N transitions in one turn
   COALESCE into ONE event carrying the ORIGINAL old state. A queue whose entries have no identity cannot obey
   that sentence, and this is the identity: MONOTONE, allocated at the enqueue, never reused within a runtime.
   MONOTONE RATHER THAN A POINTER because a handle OUTLIVES what it names — the tracker slot holds it across
   scheduler steps and the task may have run, been dropped with its document, or gone with a paged-out flow in
   between. A pointer would then be a use-after-free with no way to tell; an integer nobody re-issues names
   nothing at all, which is exactly what "remove an already-run task" must mean. JS_TASK_HANDLE_NONE is the
   never-issued value, so a zeroed field is honestly "no task". */
typedef uint64_t JSTaskHandle;
#define JS_TASK_HANDLE_NONE ((JSTaskHandle)0)

/* WHICH TASK SOURCE QUEUED ONE TASK — HTML §8.1.7.1 "Definitions"' `source` field, CARRIED BY THIS FORK AND
   NEVER INTERPRETED BY IT. §8.1.7.1 requires that "For each event loop, every task source must be associated
   with a specific task queue", and a host whose work is split across several carriers cannot check that unless
   the source travels with the work item — so it travels here, beside `is_task` and `handle`, for the same
   reason those do: a task that lands on `baseline_call_list` is handed to the enqueue hook LATER, and a fact
   the entry does not hold is a fact the handover loses.
   IT IS AN OPAQUE SCALAR AND NOT AN ENUM, WHICH IS A DECISION ABOUT THE DEPENDENCY AND NOT ABOUT TASTE. The
   values are the BROWSER's — one per task source some standard defines — and this fork includes no host header
   (quickjs.c's ECMA-402 banner states that direction and why keeping it is the SMALLER delta), so naming them
   here would be a second copy of a list the host already owns and the copy that drifts. Nothing in this file
   reads the value; it is stored, carried and handed back.
   THE ONE VALUE THIS FORK DOES STATE IS THE ABSENCE OF ONE, because a MICROTASK has no task source at all
   (§8.1.7.1 gives a source to a TASK) and every enqueue this file makes on its own account is a microtask: a
   promise reaction, a thenable job, a FinalizationRegistry cleanup. Zero, so that a zeroed field is honestly
   "no source stated" rather than silently claiming whatever the host's list happens to put first — the same
   reason the host's own sentinel is zero, and the one value the two ends have to agree on. */
typedef int JSTaskSource;
#define JS_TASK_SOURCE_UNSTATED ((JSTaskSource)0)

/* Enqueue `func(arg)` as a JOB that runs as a CALL-ROOT FLOW — the platform's route from a host edge to a page
   callback (an event listener, a timer). Not a JS_Call: the callback is the page's code and must be able to
   loop, await and fork, which a C activation cannot host. Answers the queued callback's HANDLE.
   IT MAY BE CALLED BEFORE THERE IS A FRONTIER, exactly as the TASK entry below may. An earlier version of this
   comment said otherwise — that a microtask is always queued by RUNNING script and so always has a flow to own
   its callback — and HTML §8.1.7.3 is the counterexample in one sentence: "when an algorithm running in
   PARALLEL is to await a stable state, the user agent must QUEUE A MICROTASK". §4.8.11.5 step 4 is such an
   await and §4.8.11.2 invokes it IMMEDIATELY for a `<video src>` in a document's initial markup, so the user
   agent queues that microtask while it is still creating the Document. Such a callback is BASELINE work and
   waits on the runtime until a host that owns the queues adopts it (JS_AdoptBaselineCalls), like the task below. */
JS_EXTERN JSTaskHandle JS_EnqueueCallJob(JSContext *ctx, JSValueConst func, int argc, JSValueConst *argv);
/* THE SAME, ON A TASK SOURCE rather than the microtask queue — HTML 8.1.7's other half. A platform edge that
   the spec words as "queue a task" (8.7 "Timers"'s timer task source, a queued event fire, a delivered reply) uses this
   one, and the event loop will not begin it until every microtask outstanding has run. Choosing the wrong one
   is not a performance detail: it reorders what the page observes.
   IT MAY ALSO BE CALLED BEFORE THERE IS A FRONTIER: the user agent queues a task whenever it likes, including
   while it is CREATING a Document — HTML §4.8.5's insertion steps for an `<iframe src>` in a page's initial
   markup queue §7.4 step 14's navigation, and in this engine that happens at qjs_init, before the scheduler is
   seeded. Such a task is BASELINE work and waits on the runtime until a host that owns the queues adopts it
   when it opens its session (JS_AdoptBaselineCalls; `baseline_call_list` in quickjs.c). JS_FreeRuntime aborts
   on a runtime freed still holding one, and no embedder pump ever runs it: the callback belongs to the
   timelines the host mints from the baseline.
   ANSWERS THE TASK'S HANDLE, which is what a §4.11.4-shaped task tracker stores: the caller keeps it, and hands
   it to JS_RemoveQueuedTask when the next transition must take this task back off the queue.
   `source` IS §8.1.7.1's OWN FIELD AND IS THE CALLER'S TO STATE — see JSTaskSource. It is a PARAMETER and not
   a bracket the caller sets around this call, because a parameter is a compile error for a producer that has
   not thought about the question and a bracket is a thing a producer can forget; and it is on THIS entry
   rather than on JS_EnqueueCallJob because a microtask has no source to state. */
JS_EXTERN JSTaskHandle JS_EnqueueCallTask(JSContext *ctx, JSValueConst func, int argc, JSValueConst *argv,
                                          JSTaskSource source);
JS_EXTERN void JS_SetPromiseHook(JSRuntime *rt, JSPromiseHook promise_hook,
                                 void *opaque);

/* is_handled = true means that the rejection is handled */
typedef void JSHostPromiseRejectionTracker(JSContext *ctx, JSValueConst promise,
                                           JSValueConst reason,
                                           bool is_handled, void *opaque);
JS_EXTERN void JS_SetHostPromiseRejectionTracker(JSRuntime *rt, JSHostPromiseRejectionTracker *cb, void *opaque);

/* return != 0 if the JS code needs to be interrupted */
typedef int JSInterruptHandler(JSRuntime *rt, void *opaque);
JS_EXTERN void JS_SetInterruptHandler(JSRuntime *rt, JSInterruptHandler *cb, void *opaque);

/* The allocator's refusal edge: every refusal inside js_malloc_rt, js_calloc_rt and js_realloc_rt asks this hook,
 * so an embedder holding a releasable working set (a frontier of parked flows) gives memory back at the one moment
 * the runtime cannot satisfy a request, whichever allocation that is, rather than at a watermark.
 * `wanted` is the size being obtained. Return positive if the callback freed something, and the allocation is
 * retried for as long as it keeps freeing; 0 for the physical floor, which JS_ThrowOutOfMemory refuses to show the
 * program (it CHECKs); negative for a refusal that is not the floor (a request no memory could hold, or an ask
 * whose caller recovers by its own means), and the allocation fails as with no hook installed.
 * The callback runs inside an allocation: it may free and may allocate through the system allocator, but may not
 * run JS. A nested refusal is answered 0 without consulting it, and a refusal raised while the collector owns the
 * object graph (rt->gc_phase) is never offered to it; both are enforced here, as properties of the runtime. */
typedef int JSMemoryReclaimFunc(JSRuntime *rt, void *opaque, size_t wanted);
/* The other half of the edge: an allocation the hook answered positively for is told back once its retry
 * succeeds, so an embedder that set memory aside for what it freed (the working storage of its next release)
 * takes it back after the asker is funded rather than out of the memory freed for the asker. Called outside the
 * edge's latch, so it may allocate through the system allocator; it may not run JS. */
typedef void JSMemoryFundedFunc(JSRuntime *rt, void *opaque);
JS_EXTERN void JS_SetMemoryReclaimHook(JSRuntime *rt, JSMemoryReclaimFunc *cb, JSMemoryFundedFunc *funded,
                                       void *opaque);

/* ASK THE EDGE DIRECTLY — for the OTHER allocators an embedder has. The runtime's own is not the only one that
   can hit the floor: a host that parses HTML with lexbor, or links any library whose allocator it can replace,
   reaches the wall in whichever allocator happens to ask first, and a refusal there is exactly as physical as a
   refusal here. Routing it through this entry rather than calling the embedder's callback directly is what
   keeps ONE mechanism: the same one-deep latch (so a free that allocates cannot recurse into the reclaim), the
   same refusal while the collector owns the graph, and the same installed hook. Answers non-zero if the
   callback freed something, i.e. whether the caller should retry its own allocation. */
JS_EXTERN int JS_ReclaimMemory(JSRuntime *rt, size_t wanted);
/* Such an allocator's retry succeeded after JS_ReclaimMemory answered non-zero for it: the funded half of the
   edge (JSMemoryFundedFunc), told once per funded allocation. */
JS_EXTERN void JS_ReclaimFunded(JSRuntime *rt);

/* APIClient forced-execution FLOW-CONTROL hooks — the scheduler's control over interpreter execution: the
   points at which the forced-exec engine steers a running flow, plus the one OBSERVATION of it whose lifetime
   is the same (`work`, below, and its own note says why it lives here). Each member is documented beside its
   declaration; a COUNT of them stated here would be one more thing to keep true, and it was already false.
   One concern, one owner (the scheduler), one registration (JS_SetFlowControlHooks); not optional, a NULL
   argument crashes.
     - branch:  the frame-agnostic branch decision. Returns the arm (0/1) to take when branching on a concolic
                value (the hook forks the OTHER arm as a sibling flow; arm | 0x100 additionally requests a
                frame-snapshot fork), or -1 if the value is not concolic (fall through to the normal ToBool).
     - fork:    the frame-snapshot fork. When branch returned arm | 0x100, the interpreter hands the host a
                CLONE of the flow frame taken at the forking branch; the host builds the hot sibling from it.
     - preempt: the preemption yield, and the ONE policy behind it. A flow runs as a preemptible (heap-resident)
                async-function frame; the interpreter polls a yield request at EVERY opcode boundary
                (JS_RequestFlowYield) and asks this hook there — nowhere else. Returning 1 parks the flow, which
                resumes later at that exact opcode. Where a flow MAY park is the engine's business and is
                universal; WHEN it should is this hook's, and nothing about the page's bytecode shape gates
                either. The substrate for the WFQ to interleave flows by value instead of running each to
                completion. */
/* "THIS ASK MAKES NO CLAIM ABOUT WHICH COMPLETION A REAL SESSION REACHES" — the one value outside 0..n-1 that
   an outcome fork's `real` may take, and a POSITIVE STATEMENT rather than the absence of one.
   `real` is the completion this machine's operation reaches when RUN ON THE OPERAND'S EXAMPLE. A branch has
   that answer for free: the condition carries a concrete example and coercing it to a boolean IS the arm a
   session carrying real values takes, which is what makes one arm PRIMARY and the other FORCED. An outcome has
   no condition and its arms are not booleans — they are numbered COMPLETIONS of a real operation — so nothing
   at the seam can derive it: the seam holds the operand and the operation's NAME, never its semantics, and
   deciding from the name would be a recognizer. Only the MACHINE can say, at its own definition, and this is
   what it says when it cannot: `JSON.parse` over an operand carrying no example has no completion to report,
   and an ask whose operand is example-free has none by construction.
   It is not "outcome 0". Outcome 0 is the ordinary completion, which is a statement about this engine's
   numbering; `real` is a statement about a session carrying real values, and answering the second
   with the first would invent which completion such a session reaches — the same invention as picking an arm
   for an example-free branch. A machine that cannot say passes this and behaves exactly as one that could not
   be asked: the fork happens, both arms run, neither is marked forced. */
#define JS_OUTCOME_REAL_UNSTATED (-1)
/* THE ASK SITE SPELLING, BESIDE THE CONTRACT THAT REQUIRES IT so the two cannot drift: a caller that composed
   a site by hand would be a second spelling of one fact, which is how a shared seam comes to report one line
   again. Its own stringify pair is declared here rather than borrowed from a translation unit, because a public
   contract may not depend on a macro private to one `.c` file. */
#define JS_FLOW_SITE_STR2(x) #x
#define JS_FLOW_SITE_STR(x)  JS_FLOW_SITE_STR2(x)
#define JS_FLOW_SITE_HERE    __FILE__ ":" JS_FLOW_SITE_STR(__LINE__)

typedef struct JSFlowControlHooks {
    int  (*branch)(JSContext *ctx, JSValueConst cond);
    /* A NATIVE OPERATION WHOSE COMPLETION IS ONE OF N FEASIBLE OUTCOMES — the same decision `branch` makes,
       asked from where there is no OP_if to make it at.
       `branch` needs a bytecode branch: a condition on the operand stack, an `if_pc` to resume a sibling at, a
       frame to snapshot. A C builtin has none of those, and its completion over UNKNOWN input is still a
       decision the flow must not take on its own: `JSON.parse(x)` on unknown text either yields a value or
       throws a SyntaxError, both feasible, and picking one DELETES the other arm. That is why this engine
       ABORTED at those builtins rather than answer — an abort is the honest state for a missing fork, a
       fabricated value is not.
       `over` is the unknown operand the outcome depends on and `op` names the operation ("JSON.parse"), which
       is everything the constraint key needs: the solver builds it from the operand's own source identity
       exactly as it builds a comparison's, so no grammar and no policy crosses into the engine. `n` is how
       many completions the machine declares feasible.
       `real` is the ASKING MACHINE'S OWN DECLARATION of the completion its operation reaches when run on the
       operand's example, or JS_OUTCOME_REAL_UNSTATED (above) when it cannot say. It is a parameter for the
       same reason `branch`'s arm is computed by the seam and this one is not: the answer belongs to the
       operation, and no two operations answer it alike. It decides which arm the parent KEEPS and whether the
       arm a flow ends on is FORCED, so a machine that states it makes an outcome fork report its provenance
       exactly as a branch does.
       Returns the outcome THIS flow takes (0..n-1), ORed with 0x100 when a sibling was prepared for another —
       the same protocol `branch` uses, so the fork is one mechanism and not two. -1 means no flow's decision
       state is loaded, which an asker over an unknown treats as `branch`'s -1 over one: a crash naming the ask
       (quickjs.c's JS_FLOW_UNANSWERED), never an arm.
       `site` IS THE ASKING OPCODE'S OWN `__FILE__`/`__LINE__`, CAPTURED AT THE CALL AND THREADED, and it is a
       parameter for the reason a shared seam always needs one: the policy's abort stamps the line it is
       WRITTEN at, so one assert inside the solver reported ONE line for every operation in this interpreter —
       an abort naming "a native operation" and giving its reader nothing to apply a remedy to. A pair captured
       at an INTERMEDIATE is the same defect one hop later: the policy reaches this hook through a single
       forwarding function, so a site taken there names that function for the whole tree. It is taken HERE, at
       each ask, with `JS_FLOW_SITE_HERE`.
       IT DOES NOT REPLACE `op`, which is the discriminator for the GENERIC step driver: every machine's
       declared fork is asked from one line of that driver, so the site separates the driver from the
       argument-list chains and `op` separates the machines from each other. Both are printed. */
    int  (*outcome)(JSContext *ctx, JSValueConst over, const char *op, int n, int real,
                    const char *site);
    /* The completion `outcome` already settled for (`over`, `op`) on the running flow, or -1 where none is: what
       a C body with no resume point reads where a step machine asked the same question earlier. */
    int  (*outcome_settled)(JSValueConst over, const char *op, int n);
    void (*fork)(JSContext *ctx, JSValue *clone);       /* BASE-activation fork: build the hot sibling from a frame clone.
                                                           (The deleted `replay` hook re-ran a nested/deep flow from its
                                                           start — BANNED, not byte-identical; that fork now DFAILs until a
                                                           sound async-frame snapshot is built.) */
    /* WHAT RAISED the yield request this point is answering, so a policy can answer per source. Parking is ONE
       mechanism and there is now exactly ONE place that asks this question — the per-opcode poll in the
       interpreter's dispatch (see JS_RequestFlowYield). The kind is not where the flow may park (every opcode
       boundary is), it is who wanted the thread, which is a real difference to a policy: "force every request"
       means wildly different amounts of work when the source is a loop back-edge (once per iteration) and when
       it is a call (millions of times), and a policy that cannot tell them apart must answer the same for both.
       run-test262 forces every back-edge and samples calls for exactly that reason; the solver's own policy is
       rank + the work-denominated slice and does not care which source asked. */
#define JS_PREEMPT_BACKEDGE 0
#define JS_PREEMPT_FORK     1
#define JS_PREEMPT_CALL     2
/* THE HOST ASKED FOR THE THREAD — JS_RequestFlowYield, from outside the running flow's own code. This is the
   source that has no bytecode shape behind it at all: the cooperative quantum expiring, a rank change on the
   frontier (an emit, a sibling appearing, a flow blocking on the host), RAM pressure wanting the cold tail, a
   cross-instance read needing the flow suspended. */
#define JS_PREEMPT_HOST     3
    int  (*preempt)(int kind);
    /* Is the running flow's cooperative slice spent: the budget half of `preempt`'s policy, asked from the
       interpreter's dispatch every `budget_period` dispatches so a straight-line stretch that raises nothing
       still expires the slice. A true answer only raises a JS_PREEMPT_HOST request; the poll then asks
       `preempt`, so every park decision stays in one place. The slice is denominated in retired work (the count
       `work` receives plus JS_FlowPeekRetiredWork's standing count), so the answer is a function of the flow's
       path; the period is how often it is asked and bounds the overshoot at one period. A dispatch cannot be
       evaded by the page's code shape, which is the property the raise needs. A NULL `budget` is a host
       declining the edge; installed and removed with `preempt` by one owner. */
    int      (*budget)(void);
    uint32_t budget_period;
    /* THE WORK THE RUNNING FLOW HAS RETIRED since this hook last saw it, in OPCODES — reported at the yield
     * poll, immediately BEFORE `preempt` is asked, so a flow that parks there has already banked the work it
     * did to reach that point. `units` is never 0 — a poll at which nothing was retired reports nothing rather
     * than an advance of zero, which is a real shape and not a corner (a flow resumed with a host request
     * already standing reaches its first dispatch having retired nothing). Nothing in the interpreter reads
     * the number back.
     *
     * IT IS AN OBSERVATION AND NOT A CONTROL, which is the one thing that could be misread from its home in
     * this struct. It is HERE because its correctness is a lifetime property it shares with `preempt` and with
     * nothing else: the count is only attributable while a scheduler is running flows, so the hook must be
     * installed and removed with the policy, by the same owner, in the same registration. Two registrations
     * would be two things that have to agree, and the day they disagreed the symptom would be one flow's work
     * on another flow's clock — a wrong number, silently.
     *
     * WHY THE UNIT IS OPCODES RETIRED AND NOT ONE OF THE TWO QUANTITIES BESIDE IT. An agent-global work total
     * (forks + flows + jobs + switches) moves because a SIBLING forked, so a flow's own reading would depend
     * on what else the frontier was doing; the count of times this poll was REACHED is a fact about the
     * machine, since the cooperative quantum raises the request asynchronously and "last raise wins" means a
     * raise landing on an already-raised byte adds no poll while one landing on a clear byte adds one.
     * Opcodes retired is neither: it is what this flow DID, in the order its own bytecode says, identical on
     * every schedule and across a park.
     *
     * WHICH IS WHAT MAKES IT A CLOCK. This engine has no wall clock to wait on and must not acquire one — a
     * real clock is a function of the machine and the load average, so every timestamp under it would be a
     * disagreement the solver differential reports as a scheduling bug, and a flow parked to the cold tier
     * would resume into a clock that moved without it. HIGH RESOLUTION TIME Level 3 §2.1 Clocks asks of the
     * monotonic clock only that it never decrease and that it exist within one execution of the user agent;
     * matching real-world time is what all clocks "attempt", explicitly not what they achieve.
     *
     * THE CONSUMER MUST ACCUMULATE IT EXACTLY and divide once at the read, never fold each batch into a
     * floating-point moment as it arrives: addition is not associative, so a folded moment would depend on how
     * the batches were SPLIT, and the split is the schedule-dependent poll count above. */
    void (*work)(JSContext *ctx, uint64_t units);
    /* Work a compile retires, in the same unit: 1024 source bytes the script or JSON tokenizer consumes, or units of a
       codegen pass's input, are this many units, added to the count `work` receives. 0 retires none. The conversion is
       the host's (core/timing/thread_work.h states it), so the interpreter holds no rate of its own. */
    uint32_t parse_units_per_ki;
    /* The running flow's path has reached a rest of its stand: the work JS_FlowStandArm armed has been retired
       under a page frame. Called from the interpreter's yield poll at the first dispatch after the
       crossing, so where it is called is a function of the path, after `work` has banked and before `preempt` is
       asked. The host moves the flow's stand to the code it is executing and re-arms the count. NULL declines. */
    void (*stand)(JSContext *ctx);
    /* Work 1024 JS object births retire in a driven runtime, in the same unit: their share of the cycle collections
       the heap's growth owes, which the embedder's collector steps run unbilled. 0 retires none. The conversion is
       the host's (core/timing/thread_work.h states it). */
    uint32_t birth_units_per_ki;
    /* Is a microtask queued on the running flow's event loop: the work HTML §8.1.7.3 "perform a microtask
       checkpoint" step 3 loops over, asked by step_checkpoint_run once the execution context stack under a
       returning callback is empty. NULL declines (no event loop: no checkpoint is asked). */
    int (*checkpoint_due)(JSContext *ctx);
} JSFlowControlHooks;
JS_EXTERN void JS_SetFlowControlHooks(const JSFlowControlHooks *hooks);
/* Re-arm the budget's dispatch countdown to a whole period: the scheduler calls it where a slice opens, so the
   dispatches at which the budget is asked are counted from the slice's start and are the same for a session
   resumed from the cold tier as for one that never parked. */
JS_EXTERN void JS_FlowBudgetArm(void);
/* THROW AWAY the retired-work count standing in the interpreter, attributing it to nobody — called by the
   scheduler where it switches a flow IN, which is the last instant at which anything standing there is by
   construction NOT the incoming flow's. Two things can be standing and neither is: work the HOST retired
   between two flows, and the residue of a flow that FINISHED without parking (one that parks banks at the poll
   first, so its residue is zero). A finished flow's clock is never read again and host time is no flow's time,
   so both are discarded rather than banked — which is what makes "the count `work` receives is the running
   flow's own" a property of the mechanism instead of a hope about call order. It also marks the point no
   resume point of the incoming flow lies before, which bounds what a fork's clone retires again. */
JS_EXTERN uint64_t JS_FlowDiscardRetiredWork(void);   /* returns what it discarded */
/* Retires `units` of work the host did on the running flow's behalf, into the count `work` receives next. */
JS_EXTERN void JS_FlowRetireWork(uint64_t units);
/* The running flow's work left before its stand's next rest (JSFlowControlHooks.stand): armed by the scheduler
   where it switches a flow in and by the hook, counted down by every unit retired under a page frame.
   An arm at or below zero raises the rest at once; the count keeps falling below zero until it is re-armed. */
JS_EXTERN void JS_FlowStandArm(int64_t left);
JS_EXTERN int64_t JS_FlowStandLeft(void);
/* The retired-work count standing in the interpreter, unbanked and unchanged: what a budget adds to the work
   already banked to know the running flow's whole work so far. */
JS_EXTERN uint64_t JS_FlowPeekRetiredWork(void);
/* Asked by a running step machine that is about to return JS_STEP_YIELD with no progress, only to ask the same
   question again at its next entry (a source read waiting for the snapshot the scheduler takes before it). The
   rest is the scheduler's, so the next entry continues this step: its dispatch is not counted again, and the
   yielding step asserts it retired nothing past its own dispatch. */
JS_EXTERN void JS_FlowStepReask(void);
/* Asked by a running step machine about to return JS_STEP_YIELD at a rest its own work allowance decided (a
   layout job's resting drive, core/layout/layout_job.h). It is the mark js_step_rest_offer makes when the scheduler
   takes a rest: the next entry continues the same dispatch, uncounted, so where the allowance ended, which follows
   the slice, moves no work on the path. */
JS_EXTERN void JS_FlowStepRest(void);
/* Has the running step machine's step been marked rested — the scheduler took a rest inside it, offered by the
   step or taken by a call-root flow the step started (JS_CallAsFlow)? A caller told yes yields at once: its next
   entry continues the same dispatch, uncounted. */
JS_EXTERN int JS_FlowStepRested(void);
/* Takes the retired-work count, leaving it zero: the scheduler banks it on the running flow's clock where a
   step ends with that flow still running, so work retired after the step's last poll is not lost. */
JS_EXTERN uint64_t JS_FlowTakeRetiredWork(void);
/* The running flow's births' share of the collector work not yet a whole unit, in 1024ths (the remainder
   JSFlowControlHooks.birth_units_per_ki leaves): path state the scheduler reads where it switches a flow out or
   forks it and loads where it switches one in. A take or a discard of the retired work leaves it. */
JS_EXTERN uint32_t JS_FlowBirthShareRead(void);
JS_EXTERN void JS_FlowBirthShareLoad(uint32_t share);
/* Source bytes quickjs's script and JSON tokenizers have consumed, over the process (a report). */
JS_EXTERN uint64_t JS_FlowParseBytesLife(void);
/* The share of the retired work that the script tokenizer and the codegen passes charged, over the process. */
JS_EXTERN uint64_t JS_FlowCompileWorkLife(void);
/* The compile work run over the thread, charged or re-derived in a residency span: the count a compile's progress
   and its marks (JS_SetCompileMarkHook) are measured in. */
JS_EXTERN uint64_t JS_FlowCompileProgressLife(void);
/* Charges `units` of compile work another world's stint ran and the running flow's path now pays, as compile
   work (solver/engine.c's compile payment). Between stints, outside a residency span. */
JS_EXTERN void JS_FlowChargeCompileWork(uint64_t units);
/* Offers the suspend point a compile stint offers at a mark, for a mark the running flow pays from a record
   rather than runs: nonzero when the policy takes the thread. */
JS_EXTERN int JS_FlowCompileOffer(void);
/* A residency span (core/timing/thread_work.h's): while one is open a compile's work retires nothing and is
   counted in JS_FlowResidencyWorkLife instead, and a JS object's birth retires nothing and takes no creation ordinal.
   Spans nest. */
JS_EXTERN void JS_FlowResidencyBegin(void);
JS_EXTERN void JS_FlowResidencyEnd(void);
JS_EXTERN int JS_FlowResidencyOpen(void);
/* A realization the embedder makes: an object as old as its holder, which the first flow to ask materializes for
   every member (core/dom/node.c's node wrapper), as a lazy intrinsic is (JS_AutoInitProperty). Its births retire no
   running flow's work and its creations take no creation ordinal, since which flow asked first is no fact of any path.
   What is made takes the fork generation `born`, its holder's (0 for a holder older than every flow): under the
   running flow's it would read as private to that flow, and its writes to a thing every world holds would be captured
   by none. `Begin` answers the running generation, which `End` puts back with the `born` it was given. Nothing inside
   may fork. Brackets nest. */
JS_EXTERN uint32_t JS_FlowRealizeBegin(uint32_t born);
JS_EXTERN void JS_FlowRealizeEnd(uint32_t born, uint32_t running);
/* A fork's assembly the embedder makes outside the fork hook (an arm a host act or a delivery forks): the records it
   builds for the arm are made only where the fork is taken live, so their births retire no work and their creations
   take no creation ordinal, as inside JSFlowControlHooks.fork. Brackets nest with the hook's. */
JS_EXTERN void JS_FlowAssembleBegin(void);
JS_EXTERN void JS_FlowAssembleEnd(void);
/* An analysis span (core/timing/thread_work.h's): while one is open a JS object's birth retires no share of the
   collection work on the running flow's clock, since the host's bookkeeping, not the flow's path, made it. The
   birth still counts toward the heap's growth. Spans nest. */
JS_EXTERN void JS_FlowAnalysisBegin(void);
JS_EXTERN void JS_FlowAnalysisEnd(void);
/* The interpreter's activation registers: thread-local depths one C activation raises and lowers before it
   returns (no-user-code, fork assembly, realization, analysis, key-ledger capture) and the heap census's runtime.
   None may stand across the outermost step boundary, where another flow is switched in. Answers the name of the
   first one not at rest, or NULL. */
JS_EXTERN const char *JS_FlowActivationBusy(void);
JS_EXTERN uint64_t JS_FlowResidencyWorkLife(void);
/* The share of the retired work that ran with no page frame standing (JS_RunningSiteHash would answer 0), compiles
   left out, over the thread: host work the host entered on its own, such as a rendering task's paint. */
JS_EXTERN uint64_t JS_FlowFramelessWorkLife(void);
/* Pattern bytes regexp compiles have consumed, and the rests a resting compile took, over the process (a report). */
JS_EXTERN uint64_t JS_RegExpCompileBytesLife(void);
JS_EXTERN uint64_t JS_RegExpCompileRestsLife(void);
/* Input units a compile's code generation processed, each retired as one unit of work, and the rests it took,
   over the process (a report). */
JS_EXTERN uint64_t JS_FlowCodegenInputLife(void);
JS_EXTERN uint64_t JS_FlowCodegenRestsLife(void);
/* Compiles dropped while their variable-resolution pass was parked part-way, over the process (a report). */
JS_EXTERN uint64_t JS_FlowCodegenVarsAbandonedLife(void);
/* The retired work split by the pass that retired it, over the thread, in the opcode unit: what the host's
   stretch census (solver/engine.h's `stretch_passes`) differences between two suspend-point offers to name the
   pass that held the thread. `dispatch` is every unit counted at a dispatch (opcodes, step machines' steps, regexp
   back-edges); the two after it are its non-opcode shares. The compile shares count only retired units (none in a
   residency span): `script_tokenize` a parse that can hand the thread back, `tokenize_unrested` one that cannot
   (pd_can_yield false), `compile_paid` JS_FlowChargeCompileWork's. `json_tokenize` is JSON.parse's tokenizer.
   `host` is every JS_FlowRetireWork unit, and `births` what JS object births retired
   (JSFlowControlHooks.birth_units_per_ki). */
typedef struct JSFlowWorkLedger {
    uint64_t dispatch, machine_steps, regexp_backedges;
    uint64_t script_tokenize, tokenize_unrested, json_tokenize, regexp_compile, codegen, compile_paid;
    uint64_t host, births;
} JSFlowWorkLedger;
JS_EXTERN void JS_FlowWorkLedgerRead(JSFlowWorkLedger *out);

#if APICLIENT_DEV
/* The copy-on-write audit (solver/cow_audit.h). What a flow shares is every heap thing whose birth generation is at
   or below its last fork's, `fork_gen`: the baseline, and what its path made before that fork, whose frozen chain its
   siblings stand on too. What it made since is its own and is left out. JS_CowAuditTake fingerprints the shared
   objects, closed closure cells and function body marks, with every delta off; two taken around one turn are equal
   when each write that reached a shared thing was captured. JS_CowAuditCompare calls `diff` once per part that is
   not: the thing, its class (0 for a cell or a body), the part, the property's name where it is one, and the object's creation
   name, both empty where there is none. A thing freed or replaced in the turn is no difference.
   Not covered, whatever a clean audit says: the DOM's nodes, a realm's own fields and modules' evaluation state, a
   host component's records no object owns, and the objects of a class without a record layout (JS_CowAuditBare:
   how many the fingerprint met, by class id). */
typedef struct JSCowAudit JSCowAudit;
typedef void JSCowAuditDiff(void *opaque, const void *thing, uint32_t class_id, const char *part, const char *prop,
                            const char *name);
JS_EXTERN JSCowAudit *JS_CowAuditTake(JSContext *ctx, uint32_t fork_gen);
JS_EXTERN void JS_CowAuditCompare(JSContext *ctx, const JSCowAudit *before, const JSCowAudit *after,
                                  JSCowAuditDiff *diff, void *opaque);
JS_EXTERN void JS_CowAuditFree(JSCowAudit *a);
JS_EXTERN uint32_t JS_CowAuditThings(const JSCowAudit *a);
JS_EXTERN long JS_CowAuditBare(const JSCowAudit *a, uint32_t class_id);
JS_EXTERN uint32_t JS_CowAuditBareClasses(const JSCowAudit *a);
#endif

/* APIClient TIME-TRAVEL (record/replay) hooks — the RECORD boundary of the COW time-travel executor.
   A flow's live state is (shared baseline ∘ its per-flow COW delta); rewinding a flow reverses that delta,
   replaying re-applies it. For that to be EXACT the delta must observe every mutation of SHARED baseline state
   at the instant it happens, and these callbacks ARE that observation boundary: the interpreter invokes them
   immediately BEFORE it mutates shared heap state, so the host records the pre-write value into the running
   flow's delta. Two mutation classes cover the JS heap: a normal property write (obj[atom]) and a closure CELL
   write (a captured local's V8-Context cell — a JSVarRef, not a property, so it needs its own edge). Object
   CREATION needs no separate hook: prop_write also fires before a creating write, and the host records the slot
   as "absent" so a rewind DELETES it. A flow-LOCAL object (one stamped with a generation ABOVE the delta's
   fork generation — see JS_SetFlowGen) is never shared and is skipped in prop_write's gate, so a delta stays
   O(shared state actually written). The converse is what makes the skip sound and is the reason that stamp is
   the scheduler's to bracket: an object created while NO flow is running is baseline, is shared by
   construction, and must never be skipped by anybody. Install the whole boundary ONCE with JS_SetTimeTravelHooks at engine setup — it is not
   optional and a NULL argument crashes. Baseline setup runs uncaptured NOT by leaving the hooks unset but
   because there is no CURRENT flow to capture into yet (the host routes captures to the running flow's delta). */
/* The generator-fork hook's type, named because the HOST's COW layer takes it as a parameter: the primitive
   that installs the table does not own this one entry — whoever assembles the sibling flow does. */
/* Which coroutine record a fork cloned: a generator's (JS_GenDataRef/Unref) or an async generator's
   (JS_AsyncGenDataRef/Unref). */
typedef enum JSForkRecordKind {
    JS_FORK_RECORD_GENERATOR,
    JS_FORK_RECORD_ASYNC_GENERATOR,
} JSForkRecordKind;
typedef void (*JSTimeTravelGenFork)(JSContext *ctx, JSValueConst genobj, JSForkRecordKind kind, void *base_gd,
                                    void *cur_gd);

/* A body's mark in one timeline: `entered`, one of the JS_BODY_* values below, and for JS_BODY_TAKEN the page
   epoch of the timeline that took it (JS_OrphanWalkNew), INT64_MAX for a claim's. It only rises, ordered by
   `entered` then `epoch`. */
typedef struct JSBodyMark {
    int64_t epoch;
    uint8_t entered;
} JSBodyMark;
typedef struct JSTimeTravelHooks {
    void (*prop_write)(JSContext *ctx, JSValueConst obj, JSAtom atom);  /* before writing a shared obj[atom] */
    void (*cell_write)(JSContext *ctx, void *cell);                     /* before writing a shared closure cell */
    /* Before a fast-array APPEND creates obj[idx] (idx == the dense count). The slot's BASELINE is absent, so
       the host needs no baseline lookup for it (existed=0 always) — that, and not the absence of a dedup, is
       what makes this the accumulator's hot path. It still dedups (O(1), on the hash index): a define on the
       same index captures the slot first, and a push/pop loop would otherwise add an entry per iteration for
       one slot, which is the O(shared-state-touched) invariant broken over a single element.
       The array's `length` is captured through prop_write immediately before this fires — an append writes the
       length too, and only sometimes, so it is a slot with its own entry rather than a number derived from
       these. See cow_capture_append. */
    void (*arr_append)(JSContext *ctx, JSValueConst obj, JSAtom atom);
    /* A concolic branch inside a synchronously-driven GENERATOR body forked the flow: clone_deep_flow built a
       fresh per-flow gen_data CLONE (cur_gd) of the shared generator object's execution state (base_gd is its
       current, object-owned state). The host records a per-flow gendata swap on the forking sibling's delta so
       genobj->[[GeneratorState]] resolves to cur_gd while the sibling runs and to base_gd otherwise; the sibling
       delta OWNS cur_gd (JS_GenDataRef/Unref). An async generator body's record is the same swap, `kind` naming
       it (JS_AsyncGenDataRef/Unref). */
    JSTimeTravelGenFork gen_fork;
    /* Before a NEW record (key not already present) is added to a shared Set/Map (Set.add / Map.set of a fresh
       key). The host records the KNOWN-NEW add on the current flow's delta so a snapshot-forked sibling stays
       isolated: unapply deletes the flow's added record, apply re-adds it (JS_MapAddRecord / JS_MapDeleteRecord).
       O(1), the accumulator hot path for `new Set(gen)` / `[...set]`-building — mirrors arr_append for arrays.
       An add APPENDS, so its replay appends and it carries no position. The overwrite and delete of a baseline
       record are map_mutate's, below — a sentence here used to say they "are not yet captured", which stopped
       being true when that hook was added and then read as an instruction to build it again. */
    void (*map_add)(JSContext *ctx, JSValueConst obj, JSValueConst key, JSValueConst val);
    /* Before an OVERWRITE (Map.set of an existing key: op=1, old=the current value, val=the new value) or a DELETE
       (Set.delete / Map.delete / Set.clear / Map.clear of a present record: op=2, old=the current value, val
       ignored) on a shared Set/Map. The host records a reversible undo-log entry so a snapshot-forked sibling
       stays isolated: apply replays the op, unapply inverts it (overwrite restores old; delete re-adds old).
       Completes map_add's add-only capture.
       `pos` is WHERE the inverse must put the record back: the number of LIVE records preceding it for a DELETE,
       and JS_MAP_POS_TAIL for an OVERWRITE, whose inverse creates nothing and therefore places nothing. */
    void (*map_mutate)(JSContext *ctx, JSValueConst obj, JSValueConst key, JSValueConst old_val, JSValueConst val, int op, int pos);
    /* Before a flow changes a shared object's OWN STATE — the state that is neither a property slot nor the
       class's opaque record: its EXTENSIBLE bit, its PROTOTYPE, and its [[PrimitiveValue]]/[[DateValue]]/
       [[ErrorData]] internal slot. No property hook and no engine hook could see any of them, so
       `Object.freeze(sharedCfg)`, `Object.setPrototypeOf(shared, x)` and `d.setHours(0)` on a baseline Date
       were each permanent for every sibling. One hook for the three because they are one object; the host
       captures per object and puts back what it saved (JS_ObjStateSave / Restore / Free). */
    void (*obj_state)(JSContext *ctx, JSValueConst obj);
    /* Before a flow changes a shared object's KEY LIST — a slot created or removed. The order of an object's
       keys is observable (§10.1.11.1 OrdinaryOwnPropertyKeys) and is neither a slot's state nor obj_state's: a
       removed slot put back by the slot entry is appended, so the host captures the order per object and puts
       it back after the slots (JS_ObjLayoutSave / Restore / Free). */
    void (*layout_state)(JSContext *ctx, JSValueConst obj);
    /* Before a flow ADVANCES a shared ITERATION RECORD — the engine's own class opaque behind an iterator
       object (JS_IterStateSave's arms name the classes), or a disposable stack's list,
       whose cursor says how far through the walk this object is. `obj` is the ITERATOR object.
       IT IS NOT obj_state's UNIT AND NOT prop_write's, which is why it is a hook and not a widening: an
       iteration cursor is neither a property slot nor one of the three fields every object has, and
       cow_capture_obj draws that boundary itself, in the last sentence of its own comment:
       `What is NOT here is the class's own record ... those have their own units.`
       This is that unit for the records the ENGINE owns, as cow_capture_host_record is for the ones a browser
       component owns; the difference is only who can see the layout, which is why the blob is the engine's
       (JS_IterStateSave / Restore / Free) rather than a caller-supplied offset list.
       WHY IT IS NEEDED AT ALL, since an iterator looks like the most flow-private object there is: a snapshot
       fork COPIES THE FRAME and clone_susp_frame dups each operand stack slot, so a JSValue is a REFERENCE and
       both arms walk ONE record. The cursor is then shared, each arm's advance moves the other's, and the two
       arms SPLIT one enumeration — each reporting a proper subset, with no abort and nothing to say so. That
       is a wrong answer rather than a crash, and §Solver-half makes it the common case rather than an edge
       one: an iteration over unknown input forks each iteration as its own parkable flow, so a `for...in` over
       a server-injected record is precisely the shape that forks inside the loop.
       WHAT IS CAPTURED IS THE MUTABLE HALF AND THE IMMUTABLE HALF IS ASSERTED, not saved-and-restored: a
       for-in iterator's receiver, its array-ness and its array length are written once at construction and
       never again, so a blob that put them back would be describing a fact rather than restoring a write. The
       save holds them anyway and the restore compares them, which is what makes a future write to any of them
       fail loudly here instead of being dropped on every context switch. */
    void (*iter_state)(JSContext *ctx, JSValueConst obj);
    /* Before a flow changes the ASYNC STATE of a shared object: a promise leaving PENDING, a REACTION being
       attached to one that is still pending, or a resolving-function pair latching already_resolved. The
       reaction list belongs here for the same reason the settlement does — `if (flag) p.then(h1); else
       p.then(h2);` attaches h1 in one arm only, and without capturing the attach the other arm ran h1 too. A promise created before a fork is shared baseline
       state like any other object, and settling it is a WRITE — but one no property hook can see, because it
       lives in the promise's internal slots and its reaction list. Without this the first arm to resolve wins
       and every sibling's resolve is a silent no-op, so a value that differs per arm is simply lost.
       The host captures the object's whole settlement with JS_AsyncStateSave and puts it on the running flow's
       delta; the swap restores it. Two classes, one hook, because "the settlement state of this shared async
       object" is one concept and which internal slots that means is the engine's business. */
    void (*async_state)(JSContext *ctx, JSValueConst obj);
    /* Before a flow changes a MODULE's evaluation state (16.2.1.5.3's status/capability/cycle fields). A
       module's BINDINGS are closure cells and already ride the delta through cell_write, but its evaluation
       state did not — so the first flow to evaluate a module left the record EVALUATED for every sibling, and a
       sibling that forked before the import skipped evaluation and read the exports it never wrote: TDZ
       (`region is not initialized`) instead of its own values. Under forced multi-path execution each flow is a
       possible world and each world evaluates the module once, so the state is per-flow like every other write.
       `m` is an opaque JSModuleDef*; JS_ModuleEvalStateSave/Restore is what "that state" means. */
    void (*module_eval)(JSContext *ctx, void *m);
    /* Before a flow RESUMES a shared suspended async activation — which consumes it. `base_data` is the
       activation every other arm still finds, `cur_data` a clone this flow owns; the host installs the clone on
       `closure` for the duration of this flow and records the swap on its delta, exactly as gen_fork does for a
       generator's execution state. The delta OWNS cur_data (JS_AsyncDataRef/Unref). */
    void (*async_fork)(JSContext *ctx, JSValueConst closure, void *base_data, void *cur_data);
    /* Before a flow RESUMES a suspended generator whose state record may be installed in another flow too.
       `base_gd` is the record `genobj` names now, `cur_gd` a clone (cow_ref 1); the host installs the clone on
       `genobj` for the duration of this flow and records the swap on its delta, which OWNS cur_gd
       (JS_GenDataRef/Unref), or declines when no flow owns the swap and releases it. */
    void (*gen_isolate)(JSContext *ctx, JSValueConst genobj, void *base_gd, void *cur_gd);
    /* The same for an async generator's record (JS_AsyncGenDataRef/Unref). */
    void (*agen_isolate)(JSContext *ctx, JSValueConst agobj, void *base_ad, void *cur_ad);
    /* Before a flow changes a shared ARRAY BUFFER's STORAGE STATE — any of its BYTES, or the EXTENT those bytes
       live in (`resize`/`grow`, `transfer`, a detach). `abuf` is the ArrayBuffer/SharedArrayBuffer OBJECT —
       never a view and never a raw pointer — because the buffer is what OWNS the storage and is the only name
       every writer of it agrees on.
       THE UNIT IS THE BUFFER'S BYTES AND NOT A VIEW'S ELEMENT, for three reasons the code decides rather than
       taste. (1) A DataView write has NO element: `dv.setFloat64(3, x)` writes bytes 3..10 of the buffer, a
       DataView exposes no indexed properties at all, and those bytes cross the element boundary of every view
       over that buffer — so an (object, index) slot entry cannot even name the write. (2) A Float64Array
       element cannot round-trip through a JSValue: under JS_NAN_BOXING — which is every 32-bit build, and the
       wasm one is 32-bit — __JS_NewFloat64 NORMALISES a NaN, so a payload the page stored comes back canonical
       and §Time-travel's byte-identical resume is not. (3) `fill`/`set`/`copyWithin`/`sort`/`reverse`/Atomics
       write through memmove/memset over the raw storage, where there is no per-element hook to hang a capture
       on and one entry per element would cost sizeof(CowEntry) per BYTE.
       Aliasing follows from the unit rather than being handled by it: a Float64Array and a Uint8Array over one
       buffer are one entry, because they are one storage. The host captures the buffer's state ONCE per flow
       (JS_BufferStateSave/Restore are the read/write twins the swap uses), so a loop overwriting one element a
       million times costs one entry — the delta stays O(shared state TOUCHED), which an undo log of ranges
       would not.
       CONTENTS AND EXTENT ARE ONE HOOK BECAUSE THEY ARE ONE STORAGE, and this was two. `resize`/`transfer`/
       detach had a hook of their own whose host arm could only ABORT, because an entry holding `a_len` bytes
       read off the buffer describes a length a resize takes away and names storage a detach frees. Splitting
       them cannot be repaired by giving the second one an entry too: two entries over one buffer have an ORDER,
       and a replay that puts the flow's bytes back before its length has an extent the bytes do not fit. So the
       blob is the buffer's WHOLE storage state and a flow that reaches any part of it may write any other —
       exactly the argument obj_state's one kind for three fields makes.
       WHY THE SITE IS THE MUTATION AND NOT THE SAVE, for the extent half. A save-side check can only fire for a
       buffer this flow had ALREADY captured, which is one of the two orderings. Resize FIRST and write SECOND
       and the entry is created after the fact, over the post-resize bytes: no length ever disagrees, nothing
       fires, and the sibling silently inherits both the new size and the write. A zero-length resizable buffer
       is only the extreme of that ordering (there is no byte to write before the resize, so it is ALWAYS the
       silent one) and not a separate case. Raised here, the ordering stops mattering, because the mutation
       cannot happen without passing this. */
    void (*buf_state)(JSContext *ctx, JSValueConst abuf);
    /* The running flow's timeline (its world: a fork mints a fresh one for each arm), or 0 outside a flow. Read by
       the dev assert that a continuation the clone gate reads as private was minted in the timeline resuming it. */
    uint64_t (*timeline)(void);
    /* A nonzero handle for a creation made now in the running flow's timeline, or 0 outside a flow: stamped on
       every function object this engine builds (JS_FunctionTimeline). A function object is reachable only from
       the timelines that continue its creation, so the orphan take hands over one only when `timeline_continues`
       answers nonzero for its stamp. Both NULL, as in a host that installs no flows, stamps 0 and filters
       nothing. */
    uint32_t (*timeline_handle)(void);
    int (*timeline_continues)(uint32_t handle);
    /* Every handle the running flow's timeline continues into `*chain`, borrowed until the next call; returns how
       many (0 outside a flow). The orphan take walks exactly these stamps' closures and the baseline's, and
       asserts each against `timeline_continues`. */
    uint32_t (*timeline_chain)(const uint32_t **chain);
    /* Capture a function body's mark (JSBodyMark) inside the bytecode `body` names (a JS_TAG_FUNCTION_BYTECODE
       value the entry may hold), before the running flow raises it, so a timeline that never ran or took the
       body reads JS_BODY_UNENTERED. */
    void (*body_mark)(JSContext *ctx, JSValueConst body, JSBodyMark *mark);
    /* A body that declares functions ran for the first time in the running timeline: one its call did not close over
       is from here on a body JS_OrphanWalkStep can hand over. May be NULL. */
    void (*nest_ran)(JSContext *ctx);
    /* Capture whether the closure `fn` was entered (JS_ClosureEnteredMark) before the running flow marks it. */
    void (*closure_mark)(JSContext *ctx, JSValueConst fn);
} JSTimeTravelHooks;
/* Whether, in the timeline shown, a call frame of the closure `fn` has begun or a take handed it over: 0 or 1. */
JS_EXTERN uint8_t *JS_ClosureEnteredMark(JSValueConst fn);
/* States how many drives the path that just made the closure `fn` had called, once, at its birth (JSOrphanBornFn). */
JS_EXTERN void JS_ClosureSetDrives(JSValueConst fn, uint32_t drives);
/* The mark of the bytecode `body` names (a JS_TAG_FUNCTION_BYTECODE value), the record `body_mark` above is
   handed: a cross-session read names a mark by its body. */
JS_EXTERN JSBodyMark *JS_BodyEnteredMark(JSValueConst body);
/* The values of `entered`: no frame of the body began and nothing scheduled it; the host holds a closure of it
   born on the timeline's path (JSOrphanBornFn) and nothing scheduled it; an orphan take or a claim scheduled it
   and no frame of it began; a frame of it began. */
#define JS_BODY_UNENTERED 0
#define JS_BODY_HELD      1
#define JS_BODY_TAKEN     2
#define JS_BODY_RAN       3
/* The running timeline's mark of the body of `fn`, a function object with a bytecode body. */
JS_EXTERN uint8_t JS_FunctionBodyMark(JSValueConst fn);
/* The fork generation `body` was compiled at, JS_ObjFlowGen's answer for a bytecode: JS_FLOW_GEN_COMPILE for a
   compile stint's (JS_FlowCompileStep, JS_FlowCompileModule), the running world's for an eval's or a Function
   constructor's. */
JS_EXTERN uint32_t JS_BodyFlowGen(JSValueConst body);
/* A BUFFER'S WHOLE STORAGE STATE, as an opaque owned blob — the buffer twin of JS_ObjStateSave, and engine-owned
   for the same reason: two of the things it holds are engine-internal and one of them is a REFERENCE.
 *
 * WHAT IT HOLDS is what the three operations of §25.1.6.6 ArrayBuffer.prototype.resize, §25.1.3.5
 * DetachArrayBuffer and §25.2.5.3 SharedArrayBuffer.prototype.grow between them change: the [[ArrayBufferData]]
 * block (its BYTES, copied — a restore must be able to hand storage back that a detach freed), the
 * [[ArrayBufferByteLength]], and whether the buffer is detached at all. §25.1.6.6 steps 14 and 15 are "Set
 * obj.[[ArrayBufferData]] to newBlock." and "Set obj.[[ArrayBufferByteLength]] to newByteLength."; §25.1.3.5
 * steps 4 and 5 are "Set arrayBuffer.[[ArrayBufferData]] to null." and "Set
 * arrayBuffer.[[ArrayBufferByteLength]] to 0."; and §25.1.6.8 ArrayBuffer.prototype.transfer step 2 is "Return
 * ? ArrayBufferCopyAndDetach(obj, newLength, preserve-resizability)", whose §25.1.3.3 step 15 is "Perform !
 * DetachArrayBuffer(arrayBuffer)." — so a transfer is a detach of THIS buffer plus a new one, and only the
 * detach half is this buffer's state.
 *
 * AND THE VIEWS, WHICH ARE NOT A SECOND ENTRY. Per the specification a view carries no state a resize changes:
 * §25.3.1.3 GetViewByteLength step 3 is "If view.[[ByteLength]] is not auto, return view.[[ByteLength]]." and
 * step 8 "Return byteLength - byteOffset.", so a length-tracking view's extent is DERIVED at every read from
 * the buffer's current one. This engine CACHES that derivation — `p->u.array.count`/`.u.ptr` on every typed
 * array and `ta->length` on a tracking DataView — and js_array_buffer_update_typed_arrays re-derives them, so
 * the restore re-derives rather than storing a second copy of a computed fact. ONE cached field does not
 * re-derive: that update leaves a tracking DataView's `ta->length` ALONE when the view's offset lands at or
 * past the new length, so the value it keeps is history rather than a function of the buffer, and it is read
 * back by js_dataview_getValue's bounds test. That one is recorded, for THOSE views only, and recording it is
 * why the blob holds a counted reference on each of them rather than a bare pointer — a delta outlives a flow,
 * so a view the page dropped would otherwise be a dangling name in it. Every other view costs the blob nothing,
 * which is what keeps the hot byte-write path free of per-view work. */
JS_EXTERN void *JS_BufferStateSave(JSContext *ctx, JSValueConst obj);
JS_EXTERN void  JS_BufferStateRestore(JSContext *ctx, JSValueConst obj, void *blob);
JS_EXTERN void  JS_BufferStateFree(JSRuntime *rt, void *blob);
/* The evaluation state of a module record, as an opaque owned blob — the module twin of JS_AsyncStateSave. */
JS_EXTERN void *JS_ModuleEvalStateSave(JSContext *ctx, void *m);
JS_EXTERN void  JS_ModuleEvalStateRestore(JSContext *ctx, void *m, void *blob);
JS_EXTERN void *JS_ModuleEvalStateClone(JSContext *ctx, void *blob);
JS_EXTERN void  JS_ModuleEvalStateFree(JSRuntime *rt, void *blob);
/* The [[Status]] a saved evaluation state holds (ECMAScript §16.2.1.6 Cyclic Module Records), as one
   of the JS_MODULE_EVAL_* values below. Reads the blob only. */
enum { JS_MODULE_EVAL_UNLINKED, JS_MODULE_EVAL_LINKING, JS_MODULE_EVAL_LINKED, JS_MODULE_EVAL_EVALUATING,
       JS_MODULE_EVAL_EVALUATING_ASYNC, JS_MODULE_EVAL_EVALUATED };
JS_EXTERN int   JS_ModuleEvalStateStatus(const void *blob);
/* The settlement state of a promise (state + result + the pending reaction records) or of a resolving-function
   pair (its already_resolved latch), as an opaque owned blob. NULL for an object that has neither. Restore
   puts it back exactly, so a flow's timeline is reproduced rather than replayed. */
JS_EXTERN void *JS_AsyncStateSave(JSContext *ctx, JSValueConst obj);
JS_EXTERN void  JS_AsyncStateRestore(JSContext *ctx, JSValueConst obj, void *blob);
JS_EXTERN void *JS_AsyncStateClone(JSContext *ctx, void *blob);
JS_EXTERN void  JS_AsyncStateFree(JSRuntime *rt, void *blob);
/* The same blob as bytes and values, for a sold member's head (the host's cow.c): Write hands the blob's
   values to `take`, each a reference it owns, and its other fields to `put`; Read takes the bytes through `get`
   and the values, in the order Write handed them, through `next`, whose references it keeps. */
typedef struct JSStateBlobIO {
    void (*put)(const void *p, size_t n, void *arg);
    void (*take)(JSValue v, void *arg);
    void (*get)(void *p, size_t n, void *arg);
    JSValue (*next)(void *arg);
    void *arg;
} JSStateBlobIO;
JS_EXTERN void  JS_AsyncStateWrite(const void *blob, const JSStateBlobIO *io);
JS_EXTERN void *JS_AsyncStateRead(JSContext *ctx, const JSStateBlobIO *io);
JS_EXTERN void  JS_ObjLayoutWrite(JSContext *ctx, const void *blob, const JSStateBlobIO *io);
JS_EXTERN void *JS_ObjLayoutRead(JSContext *ctx, const JSStateBlobIO *io);
#define JS_MAP_MUTATE_OVERWRITE 1
#define JS_MAP_MUTATE_DELETE    2
/* The FORK GENERATION stamped onto every object created from now on: 0 = no flow is running (baseline), else
   the running flow's generation. The scheduler owns it at ONE bracket — it opens a slice with the generation
   the previous slice left and suspends it to 0 before returning to the host, so an object the host creates
   between two slices is baseline and its writes are captured by every flow that goes on to share it. It takes
   a NUMBER and not a flag precisely so that bracket is expressible: the counter is monotonic across slices
   (JS_FlowBumpGen moves it at each fork) and restarting it would make a later object compare as older than an
   earlier fork. Replaced JS_SetFlowLocalMark(int), whose boolean nothing ever read. */
JS_EXTERN void JS_SetFlowGen(uint32_t gen);
/* Whether obj was created flow-local. The COW hook consults this: a never-forked flow skips its flow_local
   writes (truly private), but AFTER a fork those objects are shared with the snapshot sibling and must be captured. */
JS_EXTERN int  JS_IsFlowLocal(JSValueConst obj);
/* The running flow's FORK GENERATION, set by the scheduler beside its delta, and the test built on it: is this
   object shared with a sibling (created at or before the last fork) rather than private to this flow? It is the
   same question the delta asks before capturing a write, asked by the engine where a shared ACTIVATION is about
   to be consumed. */
JS_EXTERN void JS_SetFlowForkGen(uint32_t gen);
JS_EXTERN int  JS_IsFlowShared(JSValueConst obj);
/* forced-exec generational flow-local marking: JS_ObjFlowGen returns the fork generation an object was created at
   (0 = baseline); JS_FlowGen the current generation; JS_FlowBumpGen increments it (called by the host at a fork).
   An object is flow-PRIVATE to a delta iff JS_ObjFlowGen(obj) > delta's fork generation. */
JS_EXTERN uint32_t JS_ObjFlowGen(JSValueConst obj);
JS_EXTERN uint32_t JS_FlowGen(void);
JS_EXTERN uint32_t JS_FlowBumpGen(void);
/* The generation of what a compile stint creates (JS_FlowCompileStep, JS_FlowCompileModule): a parse product is
   shared by every world that reaches its bytes and written by none, so no slice is opened at this generation and
   the first slice opens above it. JS_FlowInCompileStint answers whether a stint is open on this thread. The hook
   is called with 1 as a stint opens and 0 as it closes, a pause for the running world's own act included: the
   embedder routes captures to no world between the two. */
#define JS_FLOW_GEN_COMPILE ((uint32_t)1)
typedef void JSCompileStintFunc(int open);
JS_EXTERN void JS_SetCompileStintHook(JSCompileStintFunc *fn);
JS_EXTERN int  JS_FlowInCompileStint(void);
/* Called inside a resting compile's stint at each of its marks, with the compile's own work from its start
   (JS_FlowCompileProgressLife's unit) there: a mark is the first poll a budget period past the last, so the
   marks are a function of the source and the period, whichever worlds ran the stints. */
typedef void JSCompileMarkFunc(uint64_t at);
JS_EXTERN void JS_SetCompileMarkHook(JSCompileMarkFunc *fn);
/* Is this captured slot's storage a DENSE array element (a fast Array, index inside its dense count)? Only then
   is removing the slot a shrink of the dense part; every other integer-indexed slot on an Array is an ordinary
   property JS_DeleteOwnSlot removes. Pairs with the shrink below — the delta's element half. */
JS_EXTERN int  JS_IsArrayDenseSlot(JSValueConst obj, JSAtom atom, uint32_t *idx);
/* Remove the dense elements from `count` up — the COUNT and never the `length`, which is a slot with its own
   entry (arr_append captures it). A length write is a different operation and it removes these elements too. */
JS_EXTERN void JS_ArrayTruncateDense(JSContext *ctx, JSValueConst obj, uint32_t count);
/* How an Array holds its elements, asked and put back at its `length` slot, whose delta entry carries it: the
   builtins' dense paths take other steps than the property paths, so the storage is part of the state a path's
   work is counted over and each flow stands on its own. -1 where the slot is no Array's length, else whether the
   elements are dense. The write is a swap's: to properties before the flow's slots are applied, and back to dense
   once the baseline's are restored. Its cost is the array's elements, once per switch of a flow that converted it. */
JS_EXTERN int  JS_ArrayStorage(JSContext *ctx, JSValueConst obj, JSAtom atom);
JS_EXTERN void JS_ArraySetStorage(JSContext *ctx, JSValueConst obj, bool dense);
JS_EXTERN void JS_SetTimeTravelHooks(const JSTimeTravelHooks *hooks);
/* Per-flow generator-state COW: swap a shared generator object's execution-state pointer and own clones by
   refcount (see JSTimeTravelHooks.gen_fork). The clone is opaque to the host (JSGeneratorData is engine-internal). */
JS_EXTERN void  JS_SetObjAsyncData(JSValueConst closure, void *ad);
JS_EXTERN void  JS_AsyncDataRef(void *ad);
JS_EXTERN void  JS_AsyncDataUnref(JSContext *ctx, void *ad);
JS_EXTERN void  JS_SetObjGenData(JSValueConst genobj, void *gd);
JS_EXTERN void *JS_GetObjGenData(JSValueConst genobj);
JS_EXTERN void  JS_SetObjAsyncGenData(JSValueConst agobj, void *ad);
JS_EXTERN void *JS_GetObjAsyncGenData(JSValueConst agobj);
JS_EXTERN void  JS_AsyncGenDataRef(void *ad);
JS_EXTERN void  JS_AsyncGenDataUnref(JSContext *ctx, void *ad);
JS_EXTERN void  JS_GenDataRef(void *gd);
JS_EXTERN void  JS_GenDataUnref(JSContext *ctx, void *gd);
/* A closure cell is opaque here (JSVarRef is engine-internal); the host reads/writes its value via these. */
/* A captured closure cell is OWNED by whoever holds its pointer across time — a COW delta restores cells on
   every context switch, and the cell's own frames may be long gone by then. */
JS_EXTERN void    JS_VarRefRef(void *cell);
JS_EXTERN void    JS_VarRefUnref(JSContext *ctx, void *cell);
JS_EXTERN JSValue JS_VarRefGetValue(void *cell);
JS_EXTERN void    JS_VarRefSetValue(JSContext *ctx, void *cell, JSValue val);
/* Per-flow Set/Map COW: manipulate a Set/Map's internal record directly (bypassing any JS-level method override),
   so the host's cow apply/unapply can re-add / remove the per-flow record for JSTimeTravelHooks.map_add. `obj`
   must be a Set or Map. Add sets/overwrites the record for `key` (val ignored for a Set); Delete removes it.
   A RECORD'S POSITION IS PART OF ITS STATE, because a Set/Map iterates in INSERTION order and that order is
   observable: `pos` is the number of LIVE records that must precede the re-added one, or JS_MAP_POS_TAIL to
   append — which is what every ordinary add does and what replaying one must do. It is consulted only when the
   record has to be CREATED; an overwrite writes a value into a record already in its place.
   NEITHER RETURNS A STATUS, because the two things the old -1 conflated are answered where they arise: the
   "obj is a Set/Map with live state" invariant is a DCHECK inside, and the re-add's allocation is a CHECK (an
   OOM here loses a baseline record inside a context switch and leaves an InternalError belonging to no flow). */
#define JS_MAP_POS_TAIL (-1)
/* `ord` is the ordinal a re-added record keeps, 0 for a record never put back: a walk suspended on the collection
   knows by it what it has visited. JS_MapDeleteRecord answers the ordinal of the record it removed, and
   JS_MapRecordOrd the one of the record standing for `key`, each 0 where there is none. */
JS_EXTERN void JS_MapAddRecord(JSContext *ctx, JSValueConst obj, JSValueConst key, JSValueConst val, int pos,
                               uint64_t ord);
JS_EXTERN uint64_t JS_MapDeleteRecord(JSContext *ctx, JSValueConst obj, JSValueConst key);
JS_EXTERN uint64_t JS_MapRecordOrd(JSContext *ctx, JSValueConst obj, JSValueConst key);

/* A WEAK COLLECTION'S RECORD, HELD BY THE DELTA, WITHOUT KEEPING ITS KEY ALIVE.
 *
 * The four functions above serve a WeakMap/WeakSet exactly as they serve a Map/Set — `pos` is the one thing
 * that differs, and a weak restore must carry JS_MAP_POS_TAIL because a weak collection is not iterable, so
 * the order of its records is unobservable and there is nowhere to put one back. What a weak entry may NOT do
 * is hold its key the way a strong entry does.
 *
 * A strong entry dups its key, which is right because the collection holds a counted reference too. A weak
 * collection holds its key UNCOUNTED, so a delta that dup'd one would be the only counted reference in the
 * system and the key could never die — and flows are never terminated, so that is for the session, once per
 * flow, for every object an identity map has ever seen. The VALUE is the other half: a weak record's value is
 * reachable only through its key (the ephemeron rule the engine's own mark walk implements), so holding it
 * unconditionally makes any value that can reach its key immortal.
 *
 * So a weak entry holds THIS instead. It is registered on the key exactly as a record is, and it dies by the
 * same walk: when the key goes, the cell is NEUTRALISED IN PLACE rather than freed, because the delta still
 * names it. `JS_CowWeakRefLive` is then false and every operation over the entry is a no-op — which is exact
 * and not lossy, since a dead weak key is unreachable and neither restoring its record nor removing it can be
 * observed by anything left that could ask. It is held exactly ONCE: a fork hands the entry array to a
 * segment and counts the segment, so an entry — and the cell it names — exists once however many arms reach
 * it. The free unlinks the key's record where the key is alive and finds nothing to unlink where it is not. */
typedef struct JSCowWeakRef JSCowWeakRef;
JS_EXTERN JSCowWeakRef *JS_NewCowWeakRef(JSContext *ctx, JSValueConst key,
                                         JSValueConst v_base, JSValueConst v_cur);
JS_EXTERN void          JS_FreeCowWeakRef(JSRuntime *rt, JSCowWeakRef *w);
JS_EXTERN int           JS_CowWeakRefLive(const JSCowWeakRef *w);
JS_EXTERN JSValueConst  JS_CowWeakRefKey(const JSCowWeakRef *w);
/* The two values the entry is made of: unapply writes the base, apply writes the cur. An operation that
   creates nothing on its side leaves that side UNDEFINED — an ADD has no before, a DELETE has no after. */
JS_EXTERN JSValueConst  JS_CowWeakRefBase(const JSCowWeakRef *w);
JS_EXTERN JSValueConst  JS_CowWeakRefCur(const JSCowWeakRef *w);
/* Is this collection weak? The capture side must know, because the two kinds of entry hold their key
   differently and the hooks carry the collection rather than its state. */
JS_EXTERN int           JS_IsWeakCollection(JSValueConst obj);

/* A shared object's OWN state (JSTimeTravelHooks.obj_state), saved into an engine-owned blob and put back on a
   context switch. The blob holds a reference on each owned half, so the same one restores any number of times.
   The restore is a SLOT WRITE and never [[SetPrototypeOf]]: its immutable-prototype refusal, its extensible
   test and its cycle check would each refuse inside a context switch with no flow to throw on. */
JS_EXTERN void *JS_ObjStateSave(JSContext *ctx, JSValueConst obj);
JS_EXTERN void  JS_ObjStateRestore(JSContext *ctx, JSValueConst obj, void *blob);
JS_EXTERN void  JS_ObjStateFree(JSRuntime *rt, void *blob);

/* A shared object's key order (JSTimeTravelHooks.layout_state): its String and Symbol keys in creation order,
   saved into an engine-owned blob of atom references and put back by permuting the shape. Restore asserts that
   the object holds exactly the saved keys. Write and Read carry the blob by key name (JSStateBlobIO). */
JS_EXTERN void *JS_ObjLayoutSave(JSContext *ctx, JSValueConst obj);
JS_EXTERN void  JS_ObjLayoutRestore(JSContext *ctx, JSValueConst obj, void *blob);
JS_EXTERN void  JS_ObjLayoutFree(JSRuntime *rt, void *blob);

/* A shared ITERATION RECORD's state (JSTimeTravelHooks.iter_state), saved into an engine-owned blob and put
   back on a context switch — the iterator twin of JS_ObjStateSave, engine-owned for the reason that covers
   every arm: THE RECORD IS THE ENGINE'S. Each of these structs is private to quickjs.c, so there is no caller
   anywhere who could hand the host's cow_capture_host_record an offset list for one, and that is true whatever
   a particular arm happens to own. The for-in arm has the sharper half of the same argument and it is kept
   because it is the one that would still hold if the layouts were public: what THAT record owns is an ATOM,
   a counted reference `val_off` cannot name at all, since it names JSValues. The array/string arm owns a
   JSValue, which `val_off` COULD have named — so for that one the private struct is the whole reason, which is
   why the general argument is stated first and the atom second.
   THE CLASS DECIDES THE ARMS AND AN UNKNOWN ONE CRASHES IN ALL THREE. Save's default is the gate — a class
   whose opaque record grew a cursor and reached this hook has no arm here yet, and it says so by name — and
   Restore's and Free's are then guards over a value this engine enumerates: Save accepted the class, so a blob
   that exists names a class all three know, and a default reached in either of them means the three lists have
   drifted apart. That is the assert that makes forgetting an arm impossible, and it is why there is no fourth
   place to keep in step.
   NAMED RESIDUAL — WHAT IS NOT COVERED: the for-in iterator and the array/string one have arms. Every other
   engine class whose opaque record carries a cursor its own `.next()` ADVANCES is still shared whole across a
   snapshot fork, and that is a PROPERTY rather than a list — derive today's set with
       grep -nE '^ +struct JS[A-Za-z]+ \*[a-z_]*iterator[a-z_]*;' engine/qjs/quickjs.c
   and read each record for a field its next() WRITES. That second step is the whole of the derivation and not
   a formality: run on this tree it returns records with NO cursor at all — a wrapper holding two JSValues
   written once at construction, which delegates, so the cursor it walks belongs to the wrapped iterator and is
   that object's own arm to have. A record is a member of this population because its next() writes it, never
   because its name says iterator.
   THE STRUCTURAL FACT, WHICH IS WHAT PREDICTS THE NEXT MEMBER AND WHAT DECIDES WHETHER AN EXISTING ARM IS ITS
   TEMPLATE: these records differ in WHAT THE CURSOR OWNS, and there are three shapes, of which the two built
   here are the easy ones. (a) A cursor that owns nothing beside itself — for-in's `idx` — is a scalar the
   restore puts back. (b) A cursor whose advance RELEASES AN OWNED VALUE — the array/string record dropping its
   source on exhaustion — needs the blob to hold a counted reference, which is the arm below. (c) A cursor that
   is A POSITION IN A STRUCTURE A SIBLING CAN MUTATE OR FREE, or one that DECIDES WHAT THE RECORD OWNS, is
   neither: putting back a refcounted link into a list another arm has deleted from is not restoring a value,
   and putting back an index over a half-consumed owned array without putting back the ownership double-frees
   or leaks. Nothing in (a) or (b) is a template for (c), and reading a record for its cursor's SHAPE is what
   says which one a class is before any of it is written.
   WHAT THE NEXT DIFF BUILDS: that class's arm in all three functions below, plus the capture at every place
   its advance reaches the record — through ONE accessor where the sites converge, as for_in_reach and
   array_iter_reach are, so a write site cannot be forgotten. Where the class is a shape (c), the arm is a
   subproblem of its own and the ownership question is answered before the cursor is.
   HOW ITS ABSENCE WOULD SHOW: no abort at all — a loop body that ran fewer times than its source has elements,
   with nothing in any log to say so, and an arm that runs the iterator to exhaustion ending its sibling's loop
   as well. What separates that from a loop that simply was not reached is the swap census: `cowStateAsks` and
   `cowStateMade` carry the `iter` unit per kind, so a class with no capture contributes to NEITHER, while one
   whose capture is reached and refuses contributes to the asks alone. */
JS_EXTERN void *JS_IterStateSave(JSContext *ctx, JSValueConst obj);
JS_EXTERN void  JS_IterStateRestore(JSContext *ctx, JSValueConst obj, void *blob);
JS_EXTERN void  JS_IterStateFree(JSRuntime *rt, void *blob);

/* APIClient forced-execution CONCOLIC-VALUE hooks — how a concolic (symbolic + carried example) value
   PROPAGATES through the two interpreter operators that must carry it. One concern, one owner (the concolic
   component), one registration (JS_SetConcolicHooks); not optional, a NULL argument crashes. add, cmp, rel and
   arith are asked only where an operand in the window is unknown: each consumes the window and places its answer
   in the window's first slot (sp[-2], or sp[-nops] for arith).
     - add: propagation through a CONCATENATION. A concolic operand yields the concolic result (derived shape +
            example) in sp[-2] — this is how `'/api/' + id` carries the URL shape. WHICH concatenation is the
            caller's to state (JSConcolicAddOp below); the hook never guesses it.
     - cmp: propagation through == / === . A concolic operand yields a concolic BOOL carrying the {src,op,tok}
            constraint, so `if (x === 'admin')` FORKS instead of collapsing to a concrete false. is_neq flips
            the recorded op. WHICH EQUALITY is the caller's to state (JSConcolicEqOp below) for the SAME reason
            `add` states its concatenation, and the reason is the same shape: 7.2.13 IsLooselyEqual and 7.2.14
            IsStrictlyEqual DISAGREE — `"1" == 1` is true and `"1" === 1` is false — so a hook that must run
            the comparison on the operands' concrete examples cannot do it without being told, and a hook that
            merely RECORDS the predicate was recording two different predicates under one identity.
     - absent: a read that fell off the END OF THE PROTOTYPE CHAIN — §10.1.8.1 OrdinaryGet ( obj, propertyKey,
            receiver ) step 2.b, "If parent is null, return undefined" — where that `undefined` would be a
            FABRICATION. Two different things wear that shape and must not be conflated. A missing WEB API is
            honestly absent — the page's own ReferenceError is the forcing function naming the component to
            build — while server-injected APP STATE is unknown INPUT: the server writes it for a logged-in
            visitor and did not for this one, so the read is SYMBOLIC and the auth gate FORKS to the logged-in
            arm. Collapsing it to `undefined` throws on the first field access and buries every endpoint behind
            it, which is the surface this engine exists to reach.
            IT IS ASKED FOR TWO BASES AND `obj` IS WHICH. The GLOBAL OBJECT, because a bare unresolved name and
            `window.X` are one read spelled two ways; and a RECORD THE DOCUMENT PUBLISHED into the global
            namespace (see .publish), because a server does not only write `window.__FLAGS` — it writes
            `window.gon={}` and then two of the twenty-three fields its bundle reads, and every one of the
            other twenty-one is the same unknown wearing a present parent. The engine has already established
            that `obj` is one of the two before it asks; a host that cannot NAME the base it was handed is a
            host whose registry disagrees with the engine's mark, which is a defect rather than a miss.
            Returns the concolic value, or JS_UNINITIALIZED to leave the read exactly as it was.
     - present: THE OTHER HALF OF THE SAME QUESTION, and the half without which .absent's own rule is false of
            the case it names. .absent is asked at the END of the walk, so it can only ever see a member the
            record does NOT hold — and a server that sends `window.__FLAGS={admin:false}` holds it. That read
            hits §10.1.8.1 OrdinaryGet ( obj, propertyKey, receiver ) step 3, "If IsDataDescriptor(propertyDesc)
            is true, return propertyDesc.[[Value]]", and answering `false` concretely decides `if (__FLAGS.admin)`
            for the whole program: the admin arm is never forked and every endpoint behind it is lost, which is
            EXACTLY the loss .absent exists to prevent, reached through a present slot instead of a missing one.
            The extent of that record was the server's choice against THIS visitor's credentials, so what it
            holds is a LOADED CONFIG and not a program constant: opaque for control flow, carrying the bytes the
            server sent as its EXAMPLE. Which is why it is a hook and not a value the engine invents — the
            engine has the slot, the host has the path the member is read by and the value class that carries
            both facts at once.
            ASKED FOR ONE BASE ONLY: a record the document PUBLISHED (.doc_namespace). NOT the global object,
            whose HIT is normally a builtin — `parseInt`, `Object`, `document` — so .absent's own miss predicate
            (`base == global || published`) is a WRONG predicate for a hit and is deliberately not reused: under
            it every intrinsic the page touched would become symbolic. `holder` is the record the slot was found
            ON, which is what the path names, so a record read through an inheriting receiver still reports
            under the name it was published at. `value` is BORROWED. Returns the concolic value — and the caller
            then drops its own reference to the held value — or JS_UNINITIALIZED to leave the read exactly as it
            was, which the host answers for a member the SERVER'S CHANNEL does not carry (an object-valued one:
            a child record is published in its own right and its own members are asked, and minting a fresh
            value per read would answer `a.b === a.b` false and hand the path registry an address it never
            filed).
     - publish: the document's INLINE half handing a RECORD to its EXTERNAL half, which is the one channel a
            server has for injecting per-visitor state into a bundle it ships unchanged to everybody. Called
            once per record, with the PARENT it is being published under (the global object, or a record
            already published) and the NAME, so the host can compose the path the record's members are read
            by: `gon.current_user_id`, never a bare `current_user_id` that two namespaces would collide on.
            Called for the value's own object-valued members too, deepest-last, so a server's JSON dump is
            published whole rather than one level of it.
     - rel: propagation through < <= > >= , the same shape as cmp and for the same reason: an ordering over an
            unknown is an unknown Boolean, so a session check like `cookie.indexOf("role=admin") >= 0` forks
            rather than being decided by one example. `op` is the OP_lt/lte/gt/gte opcode. */
/* The arithmetic operator a concolic result is derived for — quickjs speaks these to the host so the solver
   never has to know opcode numbers.
   THE UNARY ONES COME FIRST AND THE HOST READS THE ARITY FROM THAT ORDER (op <= JS_CARITH_DEC), so a new
   operator is APPENDED, never inserted.
   The set is 13.15.3 ApplyStringOrNumericBinaryOperator's `opText` minus `+`, plus the three unary operators
   13.5.4/13.5.5/13.5.6 and the two update operators. `+` is deliberately absent: 13.15.3 step 1 ToPrimitives
   BOTH operands and string-concatenates when either primitive is a String, so it is a different algorithm and
   has its own hook (.add) — routing it here would turn `"/api/" + cfg.region` into arithmetic.
   The BITWISE and SHIFT six are 13.12 Binary Bitwise Operators and 13.9 Bitwise Shift Operators, whose numeric
   results are 6.1.6.1.16 NumberBitwiseOp ( op, x, y ), 6.1.6.1.9 Number::leftShift ( x, y ),
   6.1.6.1.10 Number::signedRightShift ( x, y ) and 6.1.6.1.11 Number::unsignedRightShift ( x, y ). Each of
   those begins with ToInt32/ToUint32 rather than plain arithmetic, which is why the host runs the ENGINE'S own
   7.1.8 ToInt32 ( arg ) / 7.1.9 ToUint32 ( arg ) on the operands' examples instead of casting a double. */
enum { JS_CARITH_NEG = 0, JS_CARITH_PLUS, JS_CARITH_NOT, JS_CARITH_INC, JS_CARITH_DEC,
       JS_CARITH_SUB, JS_CARITH_MUL, JS_CARITH_DIV, JS_CARITH_MOD, JS_CARITH_POW,
       JS_CARITH_AND, JS_CARITH_OR, JS_CARITH_XOR, JS_CARITH_SHL, JS_CARITH_SAR, JS_CARITH_SHR };
/* The operator `cop` run by the interpreter's own slow path on concrete, non-Object operands (`b` is ignored for a
   unary one): ECMA-262 §13.15.3 ApplyStringOrNumericBinaryOperator's numeric half, or the unary and update
   operators, BigInt and Number alike. Borrows both; answers the result, or JS_EXCEPTION with the operator's own
   TypeError pending (a BigInt beside a Number, unary plus or >>> over a BigInt). The arithmetic hook computes
   an unknown's example with it. */
JS_EXTERN JSValue JS_ApplyArith(JSContext *ctx, int cop, JSValueConst a, JSValueConst b);
/* ECMA-262 §13.15.3 ApplyStringOrNumericBinaryOperator for `+` over two concrete primitives, by the interpreter's
   own js_add_slow: the String arm or §6.1.6.1.7 Number::add / §6.1.6.2.7 BigInt::add. Borrows both; answers the
   result, or JS_EXCEPTION with the TypeError pending (a BigInt beside a Number). */
JS_EXTERN JSValue JS_ApplyAdd(JSContext *ctx, JSValueConst a, JSValueConst b);

/* WHICH ALGORITHM IS CONCATENATING. Two spec operations share the .add derivation and they do NOT share its
   TYPE TEST. 13.15.3 ApplyStringOrNumericBinaryOperator step 1.c tests its own operands — "If leftPrimitive is
   a String or rightPrimitive is a String" — and takes the NUMERIC path (step 3's 7.1.3 ToNumeric, then
   6.1.6.1.7 Number::add) when neither is. 22.1.3.5 String.prototype.concat has ALREADY performed 7.1.19
   ToString on every piece at its steps 3 and 5.a, so its answer is a String always and there is no arm to pick.
   The two shared one entry for as long as the hook was string-only, and the moment its `+` arm learned 13.15.3
   that sharing became a WRONG ANSWER for concat: `x.concat(y)` over two numeric examples would have produced
   their SUM. So the CALLER states which operation it is performing — it is the only party that knows — and the
   hook never infers it from the operands. */
typedef enum JSConcolicAddOp {
    JS_CONCOLIC_ADD_PLUS,     /* 13.15.3's `+` (js_add_slow): step 1.c decides the arm */
    JS_CONCOLIC_ADD_CONCAT,   /* 22.1.3.5's string-concatenation: the string arm, unconditionally */
} JSConcolicAddOp;

/* WHICH EQUALITY THE PROGRAM WROTE — the twin of JSConcolicAddOp, and it exists for the twin reason. One hook
   serves both `==` (js_eq_slow) and `===` (js_strict_eq_slow) and was told only whether the result is negated,
   so it could neither run the comparison on concrete examples nor keep the two predicates apart in its own
   constraint key. The two algorithms genuinely differ at step 1: 7.2.14 IsStrictlyEqual returns false the
   moment SameType(x, y) is false, and 7.2.13 IsLooselyEqual coerces instead. */
typedef enum JSConcolicEqOp {
    JS_CONCOLIC_EQ_LOOSE,     /* 7.2.13 IsLooselyEqual ( x, y ): the `==` and `!=` operators */
    JS_CONCOLIC_EQ_STRICT,    /* 7.2.14 IsStrictlyEqual ( x, y ): the `===` and `!==` operators */
    /* 7.2.10 SameValueZero ( x, y ): Array.prototype.includes. It differs from 7.2.14 only in that NaN is the
       same value as NaN, so its holding arm determines the operand as `===`'s does. */
    JS_CONCOLIC_EQ_SAME_VALUE_ZERO,
} JSConcolicEqOp;

/* WHICH OPERATOR ASKED A GLOBAL NAME AND ANSWERED WITHOUT PERFORMING A [[Get]] — the third of these enums and
   it exists for the first one's reason exactly: the CALLER states which operation it is performing, because it
   is the only party that knows, and the hook never infers it from the operands. Each member settles a name it
   cannot resolve WITHOUT READING IT, so every one of them is a RECORDING and the hook returns void for all of
   them; what a host does with them differs, because a census that cannot say which operation asked has a
   number about which SPELLING the bundle happened to use.
   THIS SAID `TWO OPERATORS ... AT THE OPCODE` AND IS REWRITTEN RATHER THAN DELETED, because the clause that
   went wrong is the one a reader re-derives from the two members that were here. `Reflect.has(window, "X")` is
   the same question answered by a CALL — a step machine's request, not an operator's placement — so the enum's
   subject is an OPERATION and never an opcode, and a member reached from a builtin is not an exception to a
   rule about operators but the rule stated at the width it always had.
   IT IS A FACT AND NOT A QUESTION, which is why it is an enum rather than an `is_in` flag on the request. A bit
   meaning "was it the one I happen to care about" is a question frozen into storage, and the day a third
   operation arrives it is a second bit beside the first that can disagree with it — which is exactly what the
   third member below would have been. */
typedef enum JSConcolicAbsentOp {
    /* ECMAScript §13.5.3 "The typeof Operator"'s §13.5.3.1 "Runtime Semantics: Evaluation" step 2.a, "If
       IsUnresolvableReference(value) is true, return "undefined"." — which settles the operator BEFORE step
       2.b's GetValue. The key is an IDENTIFIER's atom, so it is a string atom by §12.7 "Names and Keywords". */
    JS_CONCOLIC_ABSENT_TYPEOF,
    /* ECMAScript §13.10.1 "Runtime Semantics: Evaluation"'s `RelationalExpression : RelationalExpression in
       ShiftExpression`, whose last step is "Return ? HasProperty(rightValue, ? ToPropertyKey(leftValue))" —
       §7.3.11 "HasProperty ( obj, propertyKey )" and never a [[Get]], so there is nothing here for a host to
       answer either. THE KEY IS THE PAGE'S and not an identifier: `ToPropertyKey` runs the page's own
       @@toPrimitive on the left operand and may yield a SYMBOL, so the engine FILTERS this arm's key where the
       `typeof` arm asserts its own. The two are not one rule with two spellings — one is a fact about the
       grammar and the other is a fact about a value a page computed. */
    JS_CONCOLIC_ABSENT_IN,
    /* THE SAME §7.3.11 "HasProperty ( obj, propertyKey )" REACHED BY A CALL RATHER THAN BY AN OPERATOR —
       `Reflect.has(window, "X")`, whose §28.1.8 "Reflect.has ( target, key )" step 3 is "Return ?
       target.[[HasProperty]](propertyKey)" and contains no [[Get]] either. It is a SEPARATE member and not a
       second spelling of the one above because the two reach this hook by routes that cannot be shared: `in`
       is a bytecode operator and is recorded at its placement, and this is a step machine's request, which
       the placement is structurally unable to see (their requests carry different outer kinds). A bundle
       writes one of the two, so a census that summed them would answer a question about which the authors
       happened to prefer.
       THE KEY IS THE PAGE'S, exactly as `in`'s is: §28.1.8 step 2 is "Let propertyKey be ?
       ToPropertyKey(key).", so `Reflect.has(window, Symbol.iterator)` is a line any bundle may write and the
       engine FILTERS this arm's key rather than asserting it. Only JS_CONCOLIC_ABSENT_TYPEOF's key is the
       grammar's. */
    JS_CONCOLIC_ABSENT_HAS_CALL,
} JSConcolicAbsentOp;

/* WHAT THE STANDARD ANSWERS AT A MISS THE ABSENT HOOK IS ASKED ABOUT, stated by the call site because only it
   knows which algorithm it is running. The host mints an unknown either way; this says what this session's
   own run reads there, which decides which arm of a later branch the session takes. */
typedef enum JSConcolicAbsentAnswer {
    /* §10.1.8.1 OrdinaryGet ( obj, propertyKey, receiver ) step 2.b: a property read that misses the chain
       answers undefined. */
    JS_CONCOLIC_ABSENT_ANSWERS_UNDEFINED,
    /* An identifier no binding resolves: §6.2.5.5 GetValue ( refRecord ) step 2 throws a ReferenceError. The operator
       forks over the unknown it is answered (js_unresolvable_fork): the path's own arm throws, the sibling reads on. */
    JS_CONCOLIC_ABSENT_ANSWERS_THROW,
} JSConcolicAbsentAnswer;

typedef struct JSConcolicHooks {
    /* The concatenation or sum of sp[-2] and sp[-1], one of them unknown, both consumed: 0 with the result in
       sp[-2], or -1 with the exception every world throws pending and both slots JS_UNDEFINED. */
    int (*add)(JSContext *ctx, JSValue *sp, JSConcolicAddOp op);
    void (*cmp)(JSContext *ctx, JSValue *sp, int is_neq, JSConcolicEqOp op);
    JSValue (*absent)(JSContext *ctx, JSValueConst obj, JSAtom name, JSConcolicAbsentAnswer answer);
    /* THE SAME MISS ON THE GLOBAL, REACHED BY AN OPERATION THAT PERFORMS NO [[Get]] AT ALL. RECORDING ONLY,
       AND THE VOID RETURN IS THE CONTRACT rather than a convenience — for EVERY member of JSConcolicAbsentOp,
       and for one reason in three spellings: no member's algorithm contains a read, so a value handed back
       here would make a step run that the standard does not have. `typeof X` answers at §13.5.3.1 step 2.a,
       BEFORE step 2.b's GetValue, so a value would make it say "object" where every browser says "undefined";
       `"X" in window` ends at §13.10.1's "Return ? HasProperty(rightValue, ? ToPropertyKey(leftValue))", which
       is §7.3.11 and never §7.3.2 Get; `Reflect.has(window, "X")` ends at §28.1.8 step 3's "Return ?
       target.[[HasProperty]](propertyKey)", which is the same §7.3.11 one call further out. `.absent` may
       decide a read; this may only watch one.
       WHY IT EXISTS AT ALL, since the decision is unchanged: the suppression `.absent` performs for a name a
       standard owns is CORRECT and SILENT, and these are the spellings that never reach it. A bundle whose
       whole feature detection is written `typeof X !== "undefined"`, `"X" in window` or `Reflect.has(window,
       "X")` — between them the dominant shape in transpiled and in hand-written code — takes the false arm on
       every guard while the host's census of unanswered names reads clean, so what is lost is not the line but
       every endpoint and every sink behind the guard. The host counts it; nothing forks and nothing is minted.
       THE KEY RULE IS NOT ONE RULE, WHICH IS THE ONE THING A CALLER MAY NOT GENERALISE ACROSS THE MEMBERS, AND
       IT IS KEYED ON THE ONE MEMBER THAT HAS THE PROPERTY RATHER THAN ON THE ONES THAT DO NOT. For `typeof`,
       `name` is the identifier's atom and §12.7 Names and Keywords makes it a string atom, so
       JS_AtomIsPublishedName holds BY CONSTRUCTION and the engine asserts it. EVERY OTHER MEMBER TAKES A KEY
       THE PAGE COMPUTED — `in` is `ToPropertyKey(leftValue)` and `Reflect.has` is §28.1.8 step 2's
       `ToPropertyKey(key)` — so the same predicate is a statement about a value a PAGE computed and
       the engine FILTERS on it before speaking to this hook. Asserting there would hand any page an abort
       switch for one line of `Symbol.iterator in window`, which CLAUDE.md §WHOSE-BYTES-STATE-THE-VALUE forbids
       outright. THE POLARITY IS THE LOAD-BEARING HALF: a member added to this enum joins the FILTER, which is
       the arm that records less and asserts nothing, rather than the assert, which is the arm that would be a
       page-held abort switch — so the safe arm is the default and the unsafe one is the one a member has to be
       named into. A host may therefore rely on the atom being nameable, and may not rely on the reason being
       the same one at every arm.
       Installed with `.absent` or not at all: a host that takes one spelling of one miss and not the others has
       a census whose zero is a fact about which spelling the page happened to use. */
    void (*absent_unresolved)(JSContext *ctx, JSAtom name, JSConcolicAbsentOp op);
    /* THE HIT ON A PUBLISHED RECORD — see the paragraph above. `holder` is the record the own data slot was
       found on and `value` is what it holds, BORROWED. */
    JSValue (*present)(JSContext *ctx, JSValueConst holder, JSAtom name, JSValueConst value);
    /* THE DOCUMENT PUBLISHING A RECORD INTO THE GLOBAL NAMESPACE — see the paragraph above. `parent` is the
       global object or a record already published under it; both are BORROWED. Installing this is what makes
       the engine mark records at all, so a host that wants neither half installs neither. */
    void (*publish)(JSContext *ctx, JSValueConst parent, JSAtom name, JSValueConst value);
    /* THE UNIT THE RUNNING FLOW IS IN: a sequence the host mints when a job or task begins and keeps across the
       unit's resumptions, so two equal readings are one run-to-completion stretch. Installing it is what makes the
       engine latch a published record's program writes (JS_RecordMemberWriteSeq). */
    uint64_t (*unit_seq)(void);
    /* THE COMPILER RESOLVED A FREE IDENTIFIER TO A GLOBAL REFERENCE — reported ONCE PER OCCURRENCE as
       resolve_scope_var rewrites it, which is the one instant at which this engine knows what a program NAMES
       independently of what any flow went on to RUN. Every other member of this table is asked from a live
       frame, so every fact they carry is a fact about a site that was REACHED; a site nobody reached has no
       frame, no operand and no moment, so no runtime edge can report it and no assert can stand on it. That
       is not a gap in this table, it is the property that makes a host's "this door was never asked" ambiguous
       between a program that names no such call and a flow that never got to one the program does make.
       `name` IS BYTES VALID FOR THE CALL ONLY and is NOT an atom, deliberately: a host holding an atom holds a
       runtime-lifetime reference the atom-leak report at JS_FreeRuntime would name, and it would have to free
       it from a teardown that has no context. The conversion is into the caller's stack buffer and allocates
       nothing; a name longer than the buffer is TRUNCATED, which can only cost a host a MISS and never invent
       one — the conservative direction for a report whose whole use is that a nonzero reading is a claim.
       `typeof_only` IS THE ONE GUARD SHAPE THIS SEAM CAN SEE AND IS NAMED FOR THE OPERATOR RATHER THAN FOR A
       CATEGORY. The parser emits an ordinary read for `x` and PATCHES it to the non-throwing form for
       `typeof x` (ECMAScript §13.5.3 "The typeof Operator" step 2.a answers an unresolvable reference without
       throwing), so the two arrive here already separated and a host can keep a name a program merely
       FEATURE-DETECTS out of a population it reads as uses. It does NOT see `window.x`, an `"x" in window` or a
       parameter a bundle shadowed the name with — all of which are property reads or local slots and reach no
       global resolution at all — so a host's count is a FLOOR over ONE SPELLING and no containment between it
       and any call count may be asserted in either direction.
       IT RECORDS AND DECIDES NOTHING, which is why it is installed with the value semantics rather than with
       the exploration set: a void return changes no arm of any run, and what it changes is whether a run can
       say why a door it owns was never asked. Reported for READS only — a write to a global, a delete and a
       Reference taken for its own sake are not a use of the name and are not reported, which is the same
       floor in the same direction.
       NO `JSContext` IS PASSED, WHICH IS A STATEMENT AND NOT AN OMISSION, and it is the one member of this
       table that takes none. What is reported is a fact about SOURCE TEXT — this program spells this name and
       nothing binds it — and a realm is a fact about the state that text will be RUN against, so a consumer
       handed one would be free to file a source fact under whichever realm happened to be compiling. Every
       other member here answers about a value in a live frame and needs the realm to answer at all; this one
       would hold a parameter no reader consults, which is the shape §A-FIELD-A-CONSUMER-DEFAULTS names one
       argument over. A per-realm census of this fact is a different row and would take it back deliberately. */
    /* AND IT ANSWERS, WHICH IS THE ONE MEMBER OF THIS TABLE WHOSE RETURN VALUE IS READ BY THE ENGINE RATHER
       THAN BY THE HOST. Nonzero says THIS IDENTIFIER IS AN ENTRY SOME NETWORK DOOR DECLARED — the host's own
       fact, because which name a component installs itself under is that component's and a table of them here
       would be the drifting second copy a generated-from-the-declaration audit forbids, drifting in the
       direction where a name that stopped matching reads as a corpus of programs none of which spells it.
       What the engine does with the answer is an order and never a bound: `JS_OrphanWalkStep` prefers a body
       that carries the bit and still hands over every other body afterwards, so nothing is dropped, nothing is
       capped and no candidate is decided not to happen — only WHEN each is taken moves. The reason it must be
       an order at all is measured: that walk enumerates `rt->gc_obj_list` in HEAP ALLOCATION ORDER, so on a
       real application bundle the first thousand candidates are whichever vendor chunk was evaluated first.
       A `typeof` READ MUST NOT RAISE IT and the host is the one that knows: `typeof fetch === "function"` is a
       FEATURE DETECT and driving the body that spells it reaches no call, so a consumer answering nonzero for
       the guarded read would order a page's capability probes ahead of its request builders. The parameter
       beside the name is what lets the host answer that without a second entry here. */
    int (*global_named)(const char *name, int typeof_only);
    /* …AND THE SAME FACT FOR THE PROPERTY SPELLING OF ONE NAME, WHICH IS THE ONE SHAPE THE MEMBER ABOVE IS
       STRUCTURALLY BLIND TO. `window.requestIdleCallback` names the same entry as a bare
       `requestIdleCallback` and reaches no global resolution at all: the member is a FIELD GET and only the
       BASE is a free identifier. So this is reported from the SAME funnel rather than from the field-get
       emitter — by the time a field get runs there is a receiver object and no compiler, and by the time the
       parser emits one nothing has yet decided whether the base is bound. Here both are settled: the funnel
       above has just established that nothing binds the base, and the member is the atom of the field get that
       IMMEDIATELY FOLLOWS in the pre-resolution bytecode.
       BOTH NAMES ARE REPORTED AND NEITHER IS JUDGED. Whether `base` denotes the global OBJECT is a fact about
       which names a realm binds to itself, which is the embedder's and not this engine's: `window`, `self` and
       `frames` are HTML §7.2.2's, `globalThis` is ECMAScript §19.1's, and `api.fetch` is a library's. A
       consumer that tests `base` against its own set is asking a SOURCE-TEXT question, which is the only kind
       available upstream of execution and is exactly as strong as a parse's — the receiver IDENTITY test that
       a parse cannot make needs the object, so it lives downstream of reach and cannot serve a row whose whole
       purpose is to be upstream of it.
       THE `typeof` SPLIT DOES NOT EXIST ON THIS SPELLING AND THAT IS WHY THERE IS NO SECOND PARAMETER.
       §13.5.3 step 2.a needs a non-throwing read only for an unresolvable REFERENCE; a property of an object
       is `undefined` when absent and never throws, so the unary parser patches nothing and `typeof window.x`
       emits the same ordinary field get as `window.x`. A host that summed this into the row it keeps for USES
       would therefore merge a population that is largely feature detection into the population it reads as
       reached, which is the one distinction the split above exists to preserve.
       ADJACENCY IS THE WHOLE TEST AND IT IS A FLOOR IN THE WITHHOLDING DIRECTION. `window?.x` puts the
       optional-chain test between the base and the field get, `window["x"]` is an array element, `self[n]` is
       a computed key that denotes no name, and a base that is not a bare identifier is not a free reference at
       all — none of those is reported, and every one of them can only cost a host a MISS.
       Installed with `.global_named` or not at all: a host taking one spelling and not the other has a census
       whose zero is a fact about which spelling the page happened to use, which is the defect both exist to
       end. */
    /* AND IT ANSWERS TOO, into the SAME bit as the member above — see that one for what the bit is and why the
       engine reads it. A host answers nonzero when `base` denotes this realm's own global AND `member` is a
       network door's entry, which are two facts only the host holds: `window`, `self`, `frames` and `globalThis`
       are the embedder's and the interpreter's intrinsics respectively, and which name a door installs itself
       under is that door's. Neither belongs in this file, so neither is here.
       THE `typeof` SPLIT CANNOT BE REPRODUCED HERE and that is a fact about the language rather than an omission
       (see the paragraph above): `typeof window.x` emits the same field get as `window.x`. So a host's nonzero
       may be a FEATURE DETECT, and that costs the order a position and never an answer — the walk hands over
       every body regardless, so a probe ordered early is a probe taken early. */
    int (*global_member_named)(const char *base, const char *member);
    void (*rel)(JSContext *ctx, JSValue *sp, int op);
    /* `typeof v` over an unknown `v`: the type string, a String where `v`'s type set fixes §13.5.3.1's row and
       an unknown String otherwise. The engine dispatches here on JS_TAG_CONCOLIC; it never answers from the
       cell's class (a callable cell would say "function" and decide `typeof x === "function"`). */
    JSValue (*type_of)(JSContext *ctx, JSValueConst v);
    /* §7.2.2 IsArray ( argument ) over an unknown `v`, for the same reason: the class test answers false for
       the cell. Returns a Boolean, or an unknown Boolean derived from `v`. */
    JSValue (*is_array)(JSContext *ctx, JSValueConst v);
    /* §20.1.3.6 Object.prototype.toString over an unknown `v`: the unknown String `[object Tag]`, whose equality with a
       tag is a question about v's type as a typeof's is. `text` (consumed) is the algorithm's answer over v's example,
       JS_UNDEFINED for none. */
    JSValue (*type_tag)(JSContext *ctx, JSValueConst v, JSValue text);
    /* §25.5.2 JSON.parse ( text [ , reviver ] ) over an unknown text with no callable reviver: step 4 returns
       ParseJSON's own value. The host mints it from `text` with `value` (consumed) as its example: a concolic
       that is a JSON value, and that names the JSON text a delivery at `text`'s source composes. */
    JSValue (*json_parse)(JSContext *ctx, JSValueConst text, JSValue value);
    /* The unknown `v` is a text §25.5.4 JSON.stringify wrote, of one structure in every world: `text` (consumed) is what it
       wrote with each unknown as its example, or as null. And, asked of any unknown, that text and the operands it was
       written from, both borrowed: their number, or 0 for a value never so stated. */
    void (*json_template_set)(JSValueConst v, JSValue text);
    int (*json_template)(JSValueConst v, JSValueConst *text, const JSValue **ops);
    /* Whether IsCallable(Get(v, key)) is false for every value the unknown `v` can be — 1 when the host can say
       so, 0 when it cannot. 27.5.1.3 step 2.i asks it of an unknown resolution with no example for `then`. */
    int (*member_never_callable)(JSContext *ctx, JSValueConst v, JSAtom key);
    /* Whether neither `link`, an unknown prototype, nor any link above it holds an enumerable String key in every world:
       14.7.5.10.2.1's walk is then over at it whatever it is. 0 when the host cannot say. */
    int (*link_enumerates_nothing)(JSContext *ctx, JSValueConst link);
    /* Whether Get(v, key) completes normally for every value the unknown `v` can be — 1 when the host can say so,
       0 when it cannot. 27.5.1.3 step 2.g's abrupt `then` read is a completion only where this answers 0. */
    int (*member_get_never_throws)(JSContext *ctx, JSValueConst v, JSAtom key);
    /* 13.3.10.3 ContinueDynamicImport's namespace (GetModuleNamespace(module)) for an import() whose specifier is
       the unknown `specifier`: an unknown derived from it, which the host knows to be a module namespace exotic
       object (10.4.6) of a module whose evaluation completed normally. */
    JSValue (*import_namespace)(JSContext *ctx, JSValueConst specifier);
    /* 13.10.1's `key in obj` over an unknown `obj`: whether it holds the key is the value's own fact, so the answer
       is an unknown boolean derived from both operands, whose example is HasProperty over `obj`'s example where
       the flow holds one; JS_TRUE where `key` is not unknown and names an own slot the record holds. Asked of an
       unknown `obj` by `in` and by the routed [[HasProperty]] (Reflect.has, a walk onto an unknown link), with `key`
       the property key. */
    JSValue (*has_property)(JSContext *ctx, JSValueConst obj, JSValueConst key);
    /* §7.3.21 OrdinaryHasInstance ( ctor, instance ) step 6 and §20.1.3.3 Object.prototype.isPrototypeOf ( value )
       step 3 at an unknown `link`: whether `target` is `link` or on its chain is the value's own fact, so the walk's
       answer is an unknown Boolean derived from both operands, which a branch forks on its two arms. The walk ends
       (§10.1.2.1 OrdinarySetPrototypeOf's note: no chain of ordinary objects has a cycle, and an unknown's
       [[GetPrototypeOf]] runs no page code). JS_UNINITIALIZED when `link` is not concolic. */
    JSValue (*chain_holds)(JSContext *ctx, JSValueConst link, JSValueConst target);
    /* 7.1.4 ToNumber OVER UNKNOWN INPUT, answered where the SPEC says the operator computes — never at the
       conversion boundary, which owes C a real number. `-x`, `~x`, `x*2`, `x**2`, `++x` yield a DERIVED
       concolic that keeps the source's identity, so a later branch still forks and a later sink still solves
       for the original source. The EXAMPLE propagates by RUNNING THE REAL OP on the operands' examples, which
       is what makes this the concolic triple rather than a taint label. Operands are at sp[-nops..sp[-1]] and
       the result is written to sp[-nops], the shape .add and .cmp already use. */
    void (*arith)(JSContext *ctx, JSValue *sp, int op, int nops);
    /* §7.1.19 ToString ( arg ) over unknown input, same rule: `String(x)` is unknown, with the source kept.
       Returns JS_UNINITIALIZED when the operand is not concolic.
       IT IS THE ANSWER FOR THE ONE ALGORITHM WHOSE RESULT *IS* THE COERCION — 22.1.1.1 String ( value ) — and
       not for ToString wherever else it appears: a builtin that merely CONSUMES a string derives its own
       result from the operand, named by its own operation, which is what step_tostring_run's JS_STEP_UNKNOWN
       does at the one sub-sequence all of them share. Two hooks would be two names for one derivation; these
       are two derivations, and their shapes say so (`String(x)` versus `x.<operation>()`). */
    JSValue (*to_str)(JSContext *ctx, JSValueConst v);
    /* §7.1.2 ToBoolean ( arg ) OVER UNKNOWN INPUT, answered by the OPERATOR for the same reason .arith and
       .to_str are: the conversion boundary underneath owes C a real boolean and has only one to give. §7.1.2
       has no ToPrimitive step, so the C answer for an unknown is whatever its REPRESENTATION is — and a
       concolic cell is an object, which JS_ToBoolFree answers `true` for. That is not a coarse
       answer, it is a DECIDED one: it deletes an arm before any OP_if can fork it, and the arm it deletes is
       the one behind every `if (!user.isAdmin) return;` a bundle writes.
       `negate` IS A PARAMETER AND NOT A SECOND HOOK, because §13.5.7 Logical NOT Operator ( ! ) is §7.1.2
       with the answer complemented and nothing else — its §13.5.7.1 Runtime Semantics: Evaluation is four
       steps of which one is the coercion and two are the complement, so there is one derivation with a
       polarity and never two derivations. So `!x` and
       `Boolean(x)` reach one implementation and `!!x` composes back to `Boolean(x)`'s own predicate rather
       than to a third one. Passing 1 asks for the complement. Asked only of an unknown. */
    JSValue (*to_bool)(JSContext *ctx, JSValueConst v, int negate);
    /* `obj[x]` with an UNKNOWN key. Not a coercion of the operand — a lookup that names no particular slot, so
       the read yields a concolic derived from the base and the key's source, or `undefined` where the key's
       known prefix misses a primitive's whole chain. Asked only where `key` is unknown. */
    JSValue (*key_read)(JSContext *ctx, JSValueConst obj, JSValueConst key);
    /* Where key_name answers the example's key, the String naming the key's identity, which a write through
       the key records on the slot it filled so a read through the same key answers what was written in every
       world (quickjs.c js_unknown_key_slot_note). JS_UNINITIALIZED where key_name already names that identity's
       own slot. */
    JSValue (*key_owner)(JSContext *ctx, JSValueConst key);
    /* Whether every world of the unknown `key` names a key no party chose: an environment unknown, which
       key_name answers by its example's key. A write, `in` and `delete` through it are the fork over the members
       its base holds (quickjs.c js_key_partition), as a read through any unknown key is. */
    bool (*key_environment)(JSContext *ctx, JSValueConst key);
    /* Whether the unknown `key` states a String key domain (its leading bytes before the first hole and a length
       bound), which lets an Object base's [[Get]] be decided over its chain's keys (GP_KEYDOMAIN). */
    bool (*key_domain_stated)(JSContext *ctx, JSValueConst key);
    /* Whether the String `s` (`n` bytes, WTF-8) lies in the domain `key` states. */
    bool (*key_domain_holds)(JSContext *ctx, JSValueConst key, const char *s, size_t n);
    /* Called where GP_KEYDOMAIN decides OrdinaryGet's miss; asserts the domain is the one `key`'s facets state. */
    void (*key_domain_missed)(JSContext *ctx, JSValueConst key);
    /* `r` is the result of a call that replaced, in the unknown String `recv`, every character in the set the
       `n` sorted inclusive pairs name (code points when `unicode`, else code units) by the String `rep`, and
       kept every other character: states the facets that fixes on `r` (its type, its code-unit class and its
       length bound). */
    void (*string_unit_map)(JSContext *ctx, JSValueConst r, JSValueConst recv, const uint32_t *pairs, int n,
                            int unicode, JSValueConst rep);
    /* The domain the unknown `v` states as a String in every world: the units its page bytes spell ahead of its
       first hole (`*prefix`, owned, possibly empty), and the set every later unit lies in, a bit per unit
       below 0x80 in `tail_ascii` and `*tail_wide` for any unit above. 0, with `*prefix` undefined, where `v`
       states no such domain. */
    int (*string_domain)(JSContext *ctx, JSValueConst v, JSValue *prefix, uint64_t tail_ascii[2], int *tail_wide);
    /* The unknown String `r` (consumed), which in every world begins with the first `k` units of the prefix
       string_domain states for `recv`, minted as those page units followed by the rest of `r`. Owned. */
    JSValue (*string_keep_prefix)(JSContext *ctx, JSValue r, JSValueConst recv, uint32_t k);
    /* `r`, minted by an algorithm every result of which lies in the `n` sorted inclusive code-unit pairs, is a
       String in every world holding only those units: states the type and the class on it. */
    void (*string_class)(JSContext *ctx, JSValueConst r, const uint32_t *pairs, int n);
    /* Whether `s` is an unknown String in every world and `v` is, in every world, at least its length: `v`'s
       affine form is the String's own length term plus a non-negative constant. */
    int (*string_length_reached)(JSContext *ctx, JSValueConst v, JSValueConst s);
    /* THE NAME an unknown key denotes, as a REAL string — the concolic's own shape. A property key must be an
       atom, which a concolic cannot be, but the shape IS a string and it is stable per source: two writes
       through the same unknown source land in the SAME slot, two different sources in different ones, and a
       read through that source finds what was written. That is a sound model of "unknown but consistent", and
       it is what lets `obj[x] = v`, `delete obj[x]`, `x in obj` and every key-taking builtin work at all.
       An environment unknown that holds an example (Math.random, a device fact, a reply) denotes §7.1.21
       ToPropertyKey of that example instead: the running world is the example's, so the operation is the real
       one at the example's key.
       Asked only where `key` is unknown. */
    JSValue (*key_name)(JSContext *ctx, JSValueConst key);
    /* THE INVERSE, ASKED WHERE A PROPERTY NAME IS HANDED BACK TO THE PROGRAM AS A VALUE. `key_name` above is
       a ONE-WAY DOOR: it spends a concolic's PROVENANCE and its DOMAIN to buy an atom, and that is the honest
       price of the sentence it cites — a key is bytes, and an unknown cannot be bytes. The price is CORRECT at
       every site that wanted bytes: a lookup, an atom a builtin is about to consume, a `@WHY` message's
       display form. It is a LOSS at exactly one shape of site, the one that wanted a VALUE.
       An ENUMERATION is that site. §14.7.5.10.2.1 %ForInIteratorPrototype%.next ( ) binds the name to a
       variable the page then computes with, so a slot named through `key_name` — `o[x] = 1`, or a record's own
       member materialised by `own_key_mint` below — reaches the page as an ordinary string: `k === "admin"` is
       then decided by comparing two concrete strings and PRUNES an arm nothing contradicts, and
       `fetch("/api/" + k)` composes a concrete path segment out of an unknown, which forks no branch and
       reports no domain. Neither of those is a smaller answer; they are a wrong one.
       So the name->value direction asks the host to answer the unknown AGAIN, and the two hooks compose:
       `o[k]` over the restored value asks `key_name` and lands back in the same slot.
       ASKED ONLY WHERE THE NAME BECOMES A VALUE THE PROGRAM OBSERVES — never at JS_AtomToString, whose callers
       want bytes by construction, and never at an atom a lookup is about to consume.
       JS_UNINITIALIZED = this string is not a name this host minted for an unknown key, which is the ordinary
       case and covers every atom the parser, the bytecode and the engine's own vocabulary produce. */
    JSValue (*key_value)(JSContext *ctx, JSValueConst name);
    /* A BUILTIN WHOSE OPERAND IS UNKNOWN produces an unknown DERIVED FROM IT, labelled with the operation the
       spec was performing ("RegExp.exec"). The same rule as .arith and .to_str, for the operations that are
       neither arithmetic nor a coercion: the operator answers, because the conversion boundary underneath owes
       C a real string and can only crash. Without it `/token=(\w+)/.exec(document.cookie)` — which is what
       reading a cookie LOOKS like in a real bundle — aborted the whole document.
       The result keeps the source's identity, so a later branch still forks and a later sink still solves for
       the original source. JS_UNINITIALIZED when the operand is not concolic. */
    JSValue (*builtin)(JSContext *ctx, JSValueConst v, const char *op, JSValue example);
    /* A builtin's own predicate over the unknown `subject`, decided by its algorithm rather than by a method the
       page read off the unknown (§22.2.7.2 RegExpBuiltinExec's match): the unknown derived by `op` from the
       subject and the `n` arguments, each the page's own spelling (a pattern's source and flags), so two
       patterns over one subject are two questions; stamped with the call predicate `op` over those arguments,
       which a branch over its truthiness files under the subject's identity on the arm it takes. `at`, unless
       JS_UNINITIALIZED, is one more operand of the derivation and not of the stamp: where a stateful regexp's
       match starts (§22.2.7.2 step 2's lastIndex), so one pattern asked at two starts is two questions.
       `example` (consumed) is the builtin's real answer over the subject's example, JS_UNDEFINED for none. */
    JSValue (*predicate)(JSContext *ctx, JSValueConst subject, const char *op, const char *const *args, int n,
                         JSValueConst at, JSValue example);
    /* `r`, a predicate a builtin answered over the unknown `subject`, is truthy only where the subject is of one of
       `lang_types` (JS_LANG_TYPE_*): a branch that takes the true arm narrows the subject to them. */
    void (*true_only_of)(JSValueConst r, JSValueConst subject, unsigned lang_types);
    /* `r`, an unknown a builtin answered over the unknown `subject`, is truthy in exactly the worlds where the
       compiled RegExp program `bc` (`len` bytes, header included) matches the subject from some index, or,
       where `from_index`, matches it from an index the page chose (a global program's lastIndex), which still
       proves a match from index 0: states the program on `r`, which a branch over r's truthiness files under
       the subject's identity on the arm it takes (both arms, or only the true arm where `from_index`). */
    void (*match_program)(JSContext *ctx, JSValueConst r, JSValueConst subject, const uint8_t *bc, size_t len,
                          int from_index);
    /* THE OPERAND'S CONCRETE EXAMPLE, so the operator can RUN THE REAL OPERATION on it and hand the answer
       back as the derived value's example. §solver is explicit that this is the only sound way an example
       propagates — the engine runs the real op on the concrete, never a rule that predicts what it would have
       produced. Returns JS_UNDEFINED when the operand carries no example yet. */
    JSValue (*example)(JSContext *ctx, JSValueConst v);
    /* §7.3.13 Call ( func, thisValue [ , argList ] ) where func is unknown: the derived unknown the call
       answers. `example` is what the engine got by running func's example on the operands' (consumed), or
       JS_UNDEFINED where it ran nothing. The engine routes every call of an unknown here
       through its step machine, never through the class's C [[Call]] entry. */
    JSValue (*call)(JSContext *ctx, JSValueConst callee, JSValueConst this_val, int argc, JSValueConst *argv,
                    JSValue example);
    /* `op` over the `n` operands (at least one unknown), carrying `example` (consumed): the value a builtin
       hands the page's code when that value is a piece of an unknown, such as a replacer's matched substring. */
    JSValue (*derived)(JSContext *ctx, const char *op, const JSValueConst *operands, int n, JSValue example);
    /* The type set (JS_LANG_TYPE_* bits) the standard fixes for `v`, an unknown `derived` just answered: the
       solver's type facet for it, so a later §6.1 type test over it is decided (`𝔽(countBytes)` is a Number). */
    void (*type_fix)(JSContext *ctx, JSValueConst v, unsigned lang_types);
    /* An algorithm's own fork over the unknown `v`'s type took the arm whose types are `admitted` (JS_LANG_TYPE_*
       bits): the running flow's type facet for `v`'s source narrows to them, so a later type test agrees. */
    void (*type_facet)(JSContext *ctx, JSValueConst v, unsigned admitted);
    /* The type set a built-in's definition declares for its normal completion (JSTrampStepDef.result_types),
       for `v`, an unknown a call of it completed with that is none of the call's operands: stated where `v`
       states none, so `Math.max(x) == undefined` is decided. A value that states one must share a type. */
    void (*result_types)(JSContext *ctx, JSValueConst v, unsigned lang_types);
    /* WHETHER THAT ANSWER IS BYTES: 1 when the operand holds an example or a determined value, either of which may
       be `undefined`, 0 when it has none. `example` spends JS_UNDEFINED on both, so an operation over a value
       whose example is `undefined` — a member the served record holds as `undefined` — asks this first. */
    int (*example_held)(JSValueConst v);
    /* The JS_LANG_TYPE_* set the unknown `v` may take on the running flow: its stated set narrowed by its type
       facet, every bit where neither states one. */
    unsigned (*lang_types)(JSValueConst v);
    /* The first character every non-empty value of a URL component's getter begins with, or 0 for none.
       This is DOMAIN, not example: `location.hash` is either the empty string or `#` followed by the fragment
       — the getter's mint states that prefix — so a builtin can rule an outcome INFEASIBLE
       without knowing the value. §solver states the case it exists for: the leading `#` makes
       `JSON.parse(location.hash)`'s success arm infeasible so it throws exactly as V8 does, and forking a
       success arm there would fabricate a completion no value of the source can produce. It is a
       feasible-refinement, which is sound-only: it prunes an arm the DOMAIN already contradicts, never one the
       domain permits. A DERIVED value (`location.hash.slice(1)`) has its own identity and no declared
       delivery, so it answers 0 and both arms stay — which is the correct answer for it. */
    int (*lead)(JSValueConst v);
    /* THE PREDICATE AN ENUMERATION OF AN UNKNOWN KEY SET FORKS ON — the question §10.1.11 [[OwnPropertyKeys]]
       ( ) cannot ask and cannot answer, handed to the seam that has a resume point.
       WHY THE ENGINE HAS TO ASK. An unknown that carries no EXAMPLE has an unknown key set: the empty List is
       a real world (the payload was `{}`, and it is the world a program branching on
       `Object.keys(x).length === 0` needs to have run) and it is a WRONG one as a FACT, because it states that
       the record holds nothing — which no run observed. So it is an ARM, and the fork needs a resume point.
       The record's own internal method has no resume point: §10.1.11 "takes no arguments and returns a normal
       completion containing a List of property keys", and it is reached from inside a C activation with no flow
       base under it, so it cannot snapshot a sibling. That, and only that, is why the ask is at the CONSUMER,
       where the enumeration is a step machine's request that can park.
       IT IS NOT THAT THE TRUE ARM CANNOT BE EXPRESSED — an earlier statement here said so and it was wrong.
       §6.1.7 The Object Type says "A property key is either a String or a Symbol." and §6.1.7.3 Invariants of
       the Essential Internal Methods requires that "Each element of the returned List must be a property key",
       and an unknown key in this engine ALREADY denotes a real String, its own shape (`key_name`), so the
       member the flow decides on is materialised under that name by `own_key_mint` below and the ordinary key
       walk lists it like any other. The List needs nothing it cannot hold; the FORK needed somewhere to stand.
       THE HOST OWNS THE KEY AND THE ENGINE NEVER SPELLS ONE. The returned value's identity is composed over the
       record's, so two consumers asking about ONE record ask ONE question and the host reads that same answer
       back when its internal method runs. An engine that built the key itself would file the question under a
       second name and no consumer's fork could answer it.
       Asked only of an unknown `record`. Returns JS_UNINITIALIZED when this enumeration carries no question: a
       record whose EXAMPLE holds the answer, whose key set is an OBSERVATION rather than an unknown, or one whose
       type set leaves it no Object. That is a positive statement, and it is why this is not a boolean. */
    JSValue (*own_keys_pred)(JSContext *ctx, JSValueConst record);
    /* MATERIALISE THE RECORD'S n-TH UNKNOWN OWN MEMBER — the arm the predicate above answers TRUE, PERFORMED.
       WHY IT IS A MATERIALISATION AND NOT A KEY HANDED BACK. A member whose name is unknown looks unable to
       reach §10.1.11 [[OwnPropertyKeys]] ( )'s answer at all, because §6.1.7.3 Invariants of the Essential
       Internal Methods requires that "Each element of the returned List must be a property key" and §6.1.7 The
       Object Type says "A property key is either a String or a Symbol." — so the arm reads as one the internal
       method cannot express. It can: an unknown key ALREADY denotes a real String in this engine, its own
       SHAPE, which is what .key_name states and what makes `o[x] = 1` then `o[x]` find one slot. So the host
       gives the member that name and an ordinary slot on the record, and the ordinary key walk underneath
       [[OwnPropertyKeys]] lists it like any other — one List, one vocabulary, and every consumer (the
       enumerable-key cursor's [[GetOwnProperty]] re-check, §20.1.2.11.1 GetOwnPropertyKeys ( value, type )'s
       String/Symbol filter, §14.7.5.10.2.1 %ForInIteratorPrototype%.next ( )) works on it unchanged.
       A SLOT IS ALSO WHAT MAKES IT PER-FLOW: the write is an ordinary property creation, so the COW delta
       captures it and the sibling that took the empty arm never sees the member.
       THE NAME IS DERIVED, NEVER INVENTED (§@H): it is composed over the record's own identity and n through
       the host's one derivation speller, so it is the same string every time this flow re-asks and a different
       one for every other record. STRING rather than Symbol is not a coin toss either — the channel these
       records stand for is a server writing a record of fields into the page, which JS_AtomIsPublishedName
       states carries no Symbol.
       `n` counts from 0 and rises only while the enumeration's chain keeps answering "another". Returns 1
       when the member is on the record, 0 when this host models no such record, -1 having thrown. It and
       own_keys_pred are on one list a table carries whole: an enumeration that decided a member exists and
       could not perform that arm would enumerate nothing, the empty-List fabrication the predicate prevents. */
    int (*own_key_mint)(JSContext *ctx, JSValueConst record, int n);
    /* The ordinal half of a creation name, asked once per page-created value the engine can name: the running
       flow's next ordinal of `stem`, the digest of the name's tag and site (everything JS_CreationName spells
       before its `#`). The ordinal is a fact of one flow's executed prefix, which only the host has: a fork
       inherits it, a park carries it, and a flow the cold tier rebuilds starts it at zero and re-mints it by
       replaying. Counted per stem, so a build that mints another population, or mints it in another order,
       moves no other stem's names.
       It must return a nonzero value distinct from every other value it returned for the same stem on the same
       flow: 0 is "no name was minted", and a repeat puts two values under one name, so one value's constraint
       decides the other's branch and an arm is lost. The engine's default answers 0 and mints nothing. */
    uint32_t (*mint_ordinal)(JSContext *ctx, uint64_t stem);
    /* Whether the running path's own value for the unknown `base` is undefined or null, where §6.2.5.5 GetValue and
       §6.2.5.6 PutValue step 3.a's ToObject throw: asked by the property operators before their [[Get]] or [[Set]].
       0 where the path holds no value for it. */
    int (*base_nullish)(JSContext *ctx, JSValueConst base);
    /* The unknown `value` a missing global name is answered with, as the running path has decided it: whether it took
       the value as truthy, which only a bound name's is; and the path's decision that the name is unbound
       (§6.2.5.5 GetValue step 2), after which the global object's property of that name reads as falsy. */
    int (*global_bound)(JSContext *ctx, JSValueConst value);
    void (*global_unbound)(JSContext *ctx, JSValueConst value);
    /* ECMAScript §21.3.2.28 Math.random ( ): the value of one call, OWNED — a Number in [+0, 1), or an unknown
       whose example is one. Derived from the asking flow's path and never from a clock, so a replay of the
       path answers the same, and distinct per call, so two calls are two unknowns. Required: the engine holds
       no generator. */
    JSValue (*random)(JSContext *ctx);
    /* ECMAScript §21.4.2.1 Date ( ...values )'s "the time value (UTC) identifying the current time", OWNED — an
       integral Number, or an unknown whose example is one. Required: the engine reads no clock. */
    JSValue (*clock)(JSContext *ctx);
} JSConcolicHooks;
/* Every member is in exactly one of four lists, and JS_SetConcolicHooks makes the installed table total over
   the first three, so the engine calls them without asking whether they are there.
   REQUIRED: the engine has no answer of its own, so a table without one is refused and no realm is built on a
   thread whose table lacks one. */
#define JS_CONCOLIC_REQUIRED(X) X(random) X(clock)
/* ASKED OF ANY VALUE: the engine asks before it knows whether a solver is there, and a host that installs none
   gets the answer that declines (0, JS_UNINITIALIZED), on which the engine computes its own. */
#define JS_CONCOLIC_ASKED_OF_ANY_VALUE(X) \
    X(key_value) X(global_named) X(global_member_named) X(mint_ordinal)
/* Asked of an unknown: called only where an operand is a value of JS_CLASS_CONCOLIC. A table carries all of them
   or none, and one that carries them carries every member asked of any value; JS_NewConcolic refuses to mint
   under a table without them, so a table without them never reaches them. */
#define JS_CONCOLIC_ASKED_OF_AN_UNKNOWN(X) \
    X(derived) X(example) X(call) X(type_fix) X(type_facet) X(result_types) X(key_domain_holds) X(key_domain_missed)          \
    X(key_domain_stated) X(string_domain) X(string_keep_prefix) X(string_unit_map) X(string_class)              \
    X(string_length_reached) X(json_parse) X(json_template_set) X(json_template) X(member_never_callable) X(link_enumerates_nothing) X(member_get_never_throws)                  \
    X(import_namespace) X(has_property) X(to_str)                                                              \
    X(builtin) X(predicate) X(true_only_of) X(match_program) X(lead) X(own_key_mint) X(base_nullish) X(global_bound) X(global_unbound) X(key_owner) \
    X(key_environment) X(lang_types) X(chain_holds) X(type_of) X(to_bool) X(is_array) X(type_tag) X(add) X(cmp) X(rel)     \
    X(arith) X(key_name) X(own_keys_pred) X(key_read) X(example_held)
/* THE EXPLORATION OVERLAY (absent, absent_unresolved, present, publish, unit_seq) is the fourth: NULL is the
   host's statement that it does not explore, read at each use. */
JS_EXTERN void JS_SetConcolicHooks(const JSConcolicHooks *hooks);
/* The concolic value kind, JS_CLASS_CONCOLIC: an unknown carrying its provenance, domain and example in a record
   the solver owns. The engine tells the kind by its class, never by asking the solver. */
JS_EXTERN bool JS_IsConcolic(JSValueConst v);
/* A class test (JS_IsArray, JS_IsError and those below) asks which algorithm made a value, and nothing says it of an unknown:
   its cell's class is this engine's own. So each is asked of a known value alone, and a dev build aborts at the site that
   asks one of an unknown, which owes the page a question of its own (Array.isArray's is g_concolic.is_array). A brand,
   JS_GetOpaque's or JS_GetClassID's, may be asked: no unknown is a platform object this engine made.
   Answers `v`. */
JS_EXTERN JSValueConst JS_ClassAskedAt(JSValueConst v, const char *test, const char *file, int line);
#if APICLIENT_DEV
#define JS_IsAsyncFunction(v) JS_IsAsyncFunction(JS_ClassAskedAt((v), "JS_IsAsyncFunction", __FILE__, __LINE__))
#define JS_IsRegExp(v) JS_IsRegExp(JS_ClassAskedAt((v), "JS_IsRegExp", __FILE__, __LINE__))
#define JS_IsMap(v) JS_IsMap(JS_ClassAskedAt((v), "JS_IsMap", __FILE__, __LINE__))
#define JS_IsSet(v) JS_IsSet(JS_ClassAskedAt((v), "JS_IsSet", __FILE__, __LINE__))
#define JS_IsWeakRef(v) JS_IsWeakRef(JS_ClassAskedAt((v), "JS_IsWeakRef", __FILE__, __LINE__))
#define JS_IsWeakSet(v) JS_IsWeakSet(JS_ClassAskedAt((v), "JS_IsWeakSet", __FILE__, __LINE__))
#define JS_IsWeakMap(v) JS_IsWeakMap(JS_ClassAskedAt((v), "JS_IsWeakMap", __FILE__, __LINE__))
#define JS_IsDataView(v) JS_IsDataView(JS_ClassAskedAt((v), "JS_IsDataView", __FILE__, __LINE__))
#define JS_IsArray(v) JS_IsArray(JS_ClassAskedAt((v), "JS_IsArray", __FILE__, __LINE__))
#define JS_IsProxy(v) JS_IsProxy(JS_ClassAskedAt((v), "JS_IsProxy", __FILE__, __LINE__))
#define JS_IsDate(v) JS_IsDate(JS_ClassAskedAt((v), "JS_IsDate", __FILE__, __LINE__))
#define JS_IsError(v) JS_IsError(JS_ClassAskedAt((v), "JS_IsError", __FILE__, __LINE__))
#define JS_IsPromise(v) JS_IsPromise(JS_ClassAskedAt((v), "JS_IsPromise", __FILE__, __LINE__))
#define JS_IsArrayBuffer(v) JS_IsArrayBuffer(JS_ClassAskedAt((v), "JS_IsArrayBuffer", __FILE__, __LINE__))
#define JS_GetTypedArrayType(v) JS_GetTypedArrayType(JS_ClassAskedAt((v), "JS_GetTypedArrayType", __FILE__, __LINE__))
#endif
/* A new concolic value owning `record`, which the record layout the solver registers on JS_CLASS_CONCOLIC frees
   and marks from then on. Refused unless the installed hooks carry the members asked of an unknown. */
JS_EXTERN JSValue JS_NewConcolic(JSContext *ctx, void *record);
/* `v`'s record, or NULL when `v` is not a concolic value. */
JS_EXTERN void *JS_GetConcolicRecord(JSValueConst v);

/* CAN THE INJECTED-STATE CHANNEL NAME THIS KEY? The channel is a server writing a RECORD OF FIELDS into the
   page (`window.gon={current_user_id:7}`), so its keys are strings and array indices; a SYMBOL is not on it.
   The ENGINE gates on this before it asks `.absent`/`.present` at all, and it is EXPORTED because the host is
   the channel's other end and composes a PATH out of the key — so the host ASSERTS the rule rather than
   trusting it. Both halves are the mechanism: a gate with nothing checking it is a gate a later route goes
   around in silence, and this one already was gone around once. §7.1.1 ToPrimitive ( input [ , preferredType ] )
   step 1.a's `? GetMethod(input, %Symbol.toPrimitive%)` misses on EVERY object, so while the miss arm asked no
   key rule, every object reachable through a global coerced to a callable unknown and step 1.b.vi threw
   `TypeError` — a whole document's worth of statements lost to a read that looked like an operator bug. */
JS_EXTERN bool JS_AtomIsPublishedName(JSRuntime *rt, JSAtom atom);
/* The unit (JSConcolicHooks.unit_seq) of the most recent program write ([[Set]] by the page's code, not a
   literal's definition) to member `prop` of document record `holder`, in the running flow. Answers 0 when no
   program write to it was latched. */
JS_EXTERN int JS_RecordMemberWriteSeq(JSContext *ctx, JSValueConst holder, JSAtom prop, uint64_t *seq);

/* …AND IS IT AN INDEX RATHER THAN A NAME? The two keys the answer above admits are not spelled the same way,
   and a provenance is the EXPRESSION THE RUN BUILT (§@H) — `__STATE__.users[0].role` is one a reader can
   paste and `__STATE__.users.0.role` is a syntax error wearing a path. That distinction used to cost nothing
   because an index key reached the channel only when a server wrote one (`{"0":…}`); it is now the ordinary
   case, because the walk descends through the LISTS a server's tree is made of and every element is reached
   by its index.
   ASKED OF THE ATOM AND NOT OF ITS SPELLING, which is the whole reason it is exported rather than re-derived:
   a digit test on the C string cannot tell `x[1]` from `x["01"]` — ECMAScript §6.1.7 The Object Type makes an
   array index a canonical numeric string, so "01" is a NAME — and a host that guessed would compose one path
   for two different keys, which is the collision the symbol rule already refuses one key kind for. */
JS_EXTERN bool JS_AtomIsIndexName(JSAtom atom);

/* APIClient @S — THE JS-CONTEXT CODE-EXECUTION SINK, ANNOUNCED BY THE ENGINE THAT OWNS IT.
 *
 * The other two sink classes belong to the HOST: a markup sink is `element.innerHTML` and a URL sink is a
 * navigation, and both are members of browser components, so the detector is called from the component that
 * performs the operation. `eval` is not: 19.2.1 "eval ( source )" and 20.2.1.1.1 CreateDynamicFunction are
 * ECMAScript intrinsics and live in this file, so this file is the only place that can say a value was offered
 * to a program evaluation. Without this seam the whole JS-context derivation was reachable only from a
 * fixture, and a real page's `eval(prefix + attackerInput)` was detected by nothing at all.
 *
 * IT IS A HOOK AND NOT A SELECTOR, and the test is structural rather than a claim: it has NO return value, so
 * there is nothing for the algorithm to route on, and 19.2.1.1 proceeds byte-identically whether a host
 * registered one or not. A host that registers none (the qjs shell, a conformance host) is told nothing and
 * behaves exactly as upstream does.
 *
 * `src` is the value 19.2.1.1 step 1 was handed, announced BEFORE step 2 ("If source is not a String, return
 * source") tests it, and BOTH arms are announced because those two arms are the sink's two halves:
 *   - the NON-STRING arm is where the sink is DETECTED. Unknown external input is an object of the solver's
 *     value class, so `eval(location.hash)` takes step 2 and returns unevaluated — this engine can compile no
 *     program because the unknown names none, exactly as HTML 8.7 "Timers"'s string-handler arm cannot.
 *   - the STRING arm is where an @S CANDIDATE is read. A candidate re-run substitutes a concrete payload at
 *     the source, so the page's own concatenations and filters build a real string, and the detector must see
 *     the very bytes that are about to be compiled — to scan them per ECMAScript 12 for the lexical state the
 *     attacker's bytes sit in, and to observe a breakout arriving at its own sink.
 * The bytes are then COMPILED AND RUN by this engine, and that is what proves a PoC: the sink's own evaluation
 * IS the fire oracle, so no host may model a second one beside it.
 *
 * BORROWED: the hook must not free `src` and must not retain it past the call. */
typedef void JSEvalSinkFunc(JSContext *ctx, JSValueConst src);
/* NULL is a legitimate argument and means "no host is listening" — which is what a conformance host is, and
   what a solver host becomes once it has torn down the store the detector writes into. */
JS_EXTERN void JS_SetEvalSinkHook(JSEvalSinkFunc *cb);

/* ECMAScript §19.2.1.2 HostEnsureCanCompileStrings, with the parameter list Dynamic Code Brand Checks §2 gives it
 * and HTML §8.1.6.2 HostEnsureCanCompileStrings(realm, parameterStrings, bodyString, codeString, compilationType,
 * parameterArgs, bodyArg) implements. §19.2.1.1 PerformEval step 5 performs it for a direct and an indirect
 * eval, §20.2.1.1.1 CreateDynamicFunction for the four Function constructors, and ShadowRealm §3.1.3
 * PerformShadowRealmEval step 1 in its eval realm.
 *
 * The host's implementation can run page code (HTML's reaches the Trusted Types default policy's createScript),
 * so it is a FUNCTION the engine calls on the trampoline, never a C callback:
 *     hook(parameterStrings, bodyString, codeString, compilationType, parameterArgs, bodyArg)
 * with the two lists as Arrays and compilationType a JSCompilationType. A normal completion permits the compile
 * and its value is ignored; a throw refuses it and is the evaluation's completion. The engine performs it once
 * per evaluation: a rest or a fork after it carries its answer and never asks again.
 * `realm`'s hook, held per realm; JS_UNDEFINED (the initial value) is §19.2.1.2's default implementation. */
typedef enum JSCompilationType {
    JS_COMPILATION_DIRECT_EVAL = 0,
    JS_COMPILATION_INDIRECT_EVAL,
    JS_COMPILATION_FUNCTION,
} JSCompilationType;
JS_EXTERN void JS_SetHostEnsureCanCompileStrings(JSContext *realm, JSValueConst hook);
/* Dynamic Code Brand Checks' HostGetCodeForEval(argument) for an Object: the source text a code-like object stands for,
 * owned (a String, or an unknown), or JS_UNDEFINED for any other object. PerformEval and CreateDynamicFunction ask it
 * before they look at the argument's type. It runs no page code. NULL is a host with no code-like objects. */
typedef JSValue JSCodeForEvalFunc(JSContext *ctx, JSValueConst argument);
JS_EXTERN void JS_SetHostGetCodeForEval(JSCodeForEvalFunc *cb);

/* Forced-execution FLOW API — the host CALLS these to create / drive / snapshot / free flows. (The preempt
   CALLBACK that parks a running flow lives in JSFlowControlHooks above; these are the host-driven counterpart.)
   A flow runs as a preemptible heap-resident async-function frame, so it interleaves under the WFQ.
   JS_FlowNew IS THE COMPOSITION OF JS_FlowCompileStep AND JS_FlowInstantiate WITH THE COMPILE SEAM UNARMED — one program per
   call, the closure freed on the way out, and no `pcompile`, so the parse cannot hand the thread back. That is
   a host DECLINING an edge exactly as a NULL `JSFlowControlHooks.budget` is, and it gets the parse it always
   got.
     THERE USED TO BE A THIRD ENTRY BESIDE THESE THREE, the same composition with `pcompile` threaded through it, and it is
   recorded rather than quietly dropped because it is the shape a reader re-derives: a composed entry LOOKS
   like the natural place to put the seam. It is the one place the seam's only real consumer cannot use it. A
   host that wants N flows crossing one document's script sequence to PARSE that sequence once rather than
   once each HOLDS the closure, so it calls JS_FlowCompileStep and JS_FlowInstantiate itself; a composition
   that frees the closure on its way out has nothing to offer it, and what was left was a capability with no
   consumer. */
JS_EXTERN JSValue *JS_FlowNew(JSContext *ctx, const char *src, size_t len, const char *filename, int eval_flags);
/* THE TWO HALVES OF A FLOW'S CONSTRUCTION, SEPARATELY, BECAUSE ONLY ONE OF THEM IS PER-FLOW. A parsed program's
   bytecode is a fact about the SOURCE BYTES and its frame is a fact about ONE ACTIVATION: JS_FlowInstantiate
   dups what it needs and writes nothing to the closure or its bytecode, so ONE closure instantiates into any
   number of independent frames — which is what a concolic fork already rests on, since a cloned frame dups
   `cur_func` and the sibling runs the SAME bytecode as its parent. JS_FlowNew is their composition and not a
   third implementation of either.
     WHAT THEY ARE FOR: a host that wants N flows crossing one document's script sequence to PARSE that sequence
   once rather than once each. It holds the closure from JS_FlowCompileStep and instantiates it per flow. Holding
   one is a promise about the REALM and nothing else lets the holder off it — JS_FlowInstantiate asserts that the
   closure's bytecode realm IS the ctx it is building the frame in, because JS_CallInternal takes the running
   realm from the BYTECODE and a frame built over a foreign closure would run its body against the compiling
   realm's global and intrinsics. The NAME and the eval FLAGS are baked into the bytecode too (the module map
   key, the base a relative `import()` resolves against, whether the source was an inline script), so a holder
   reuses a closure only for a program that agrees on all three.
     JS_FlowCompileStep answers 1 (*pfn holds the closure, which the CALLER now owns and must free), 0
   (SUSPENDED — *pcompile holds the parse, call again with the same arguments) or -1 (the parse failed; the
   exception is pending). JS_FlowInstantiate answers a frame handle, or NULL with the exception pending; it does
   NOT consume `fn`.
     …AND THE PARSE'S SUSPEND POINT IS THE ONE THIS ENGINE HAD NOWHERE TO PUT. The PARSE is the one span here
   that is O(a length the PAGE chose) and could not rest at any input size: three of the four raise kinds this header
   declares (JS_PREEMPT_BACKEDGE, JS_PREEMPT_FORK, JS_PREEMPT_CALL) are raised from the interpreter's DISPATCH, which a
   parse never reaches, so a compile polled nothing for its whole length. It polls now, from its own production
   dispatch, through the SAME budget hook and the SAME preempt policy as the interpreter — one park decision,
   still in one place. A `pcompile` of NULL is a caller DECLINING that edge, exactly as a NULL
   `JSFlowControlHooks.budget` is, and JS_FlowNew is that spelling.
     THE RESUME IS BYTE-IDENTICAL AND NOT A RE-PARSE. What is suspended is the descent's explicit frame stack,
   whose chunks are allocated once and never moved, so the frames, the JSFunctionDef chain and every
   break/continue linkage stay at the addresses they already hold; nothing is serialised and nothing is
   rebuilt. The park is in RAM only, held by whoever holds the carrier: the cold tier writes no compile and a
   paged-out flow's recipe replay reaches the compile again (solver/cold.h's same-build delta residual).
     THE SOURCE AND THE FILENAME ARE BORROWED FOR THE WHOLE COMPILE and not merely for one call — the parse
   reads them across every stint — so a caller that offers `pcompile` is promising those bytes outlive it. */
JS_EXTERN int JS_FlowCompileStep(JSContext *ctx, const char *src, size_t len, const char *filename,
                                 int eval_flags, JSValue *pfn, void **pcompile);
JS_EXTERN JSValue *JS_FlowInstantiate(JSContext *ctx, JSValueConst fn);
/* Release a compile the host is never going to finish — the flow it belonged to is being freed with its
   program still half-parsed. It is a no-op on a NULL slot, so a teardown may call it unconditionally. */
JS_EXTERN void JS_FlowCompileDrop(JSContext *ctx, void **pcompile);
/* A FLOW WHOSE WHOLE PROGRAM IS ONE CALL — `func(argv…)` with `this_val` as the receiver. The third way to make
   a flow, beside a SOURCE and a CLONE, and the one ORPHAN-INVOKE needs: a function nothing has called is
   reachable only by calling it, and a host that JS_Calls it from C runs it in an activation with no flow base
   under it, which is the drive-to-completion this engine aborts on. The base built here is the one a promise
   reaction runs on, so `func` may be of any kind and a loop or an await inside it PARKS like any other flow's.
   A throw is the flow's completion and arrives through JS_FlowResume's `pres` exactly as a program's does.
   WHETHER THE CALL'S RESULT ARRIVES THERE TOO IS THE CALLER'S TO STATE, and it is a required argument rather
   than a default because the two answers are not interchangeable and neither is safe to assume. A host that
   drives a call for its SIDE EFFECTS (an orphan invoked to see what it reaches, a report of an exception) has
   no use for the value and must not be handed one: `pres` is read by arms that dispatch on its TYPE, so a
   driven function returning a string would arrive at a reader asking whether a javascript: URL evaluated to
   one. A host that drives a call for its ANSWER — an algorithm queued as a task whose completion value IS the
   fact the caller needs, which is what HTML §6.10.1 "Close requests"' step 9 is — must be handed it, and a
   `false` here is then a reader whose producer produces nothing, with `JS_UNDEFINED` standing in for the
   answer and no way to tell that apart from a real one.
   take_result FALSE: the result is discarded here and `pres` is JS_UNDEFINED on a normal completion.
   take_result TRUE:  the result is handed to `pres` and the CALLER OWNS IT (it frees it, exactly as it frees a
   program flow's completion value).
   Resumed, cloned and freed by the three calls below; a CLONE keeps this answer, because a forked arm of a
   call flow completes the same call and owes its completion to the same host.
   NULL if the allocation failed (the exception is live). */
JS_EXTERN JSValue *JS_FlowNewCall(JSContext *ctx, JSValueConst func, JSValueConst this_val,
                                  int argc, JSValueConst *argv, bool take_result);
/* IS THIS HANDLE A CALL FLOW (JS_FlowNewCall's) rather than a program flow (JS_FlowNew's)? A program's
   completion advances a document's script sequence and its throw is the page's; a call's completion advances
   nothing and its throw belongs to whoever made the call. A host running both must be able to tell them apart,
   and a position in a script sequence cannot say: a program the running call queues moves the cursor back
   inside the sequence while the call frame is still live. */
JS_EXTERN int      JS_FlowIsCall(const JSValue *flow);
/* IS THIS HANDLE A PROGRAM FLOW (JS_FlowNew's)? — AND IT IS NOT `!JS_FlowIsCall`, WHICH IS THE WHOLE REASON IT
   EXISTS. There are THREE kinds of base, not two: a PROGRAM this host compiled (JS_FlowNew), a CALL this host
   built (JS_FlowNewCall), and an ACTIVATION THIS HOST NEVER CREATED — the clone JS_FlowClone takes at a
   concolic branch inside a body the scheduler drives directly, which is a module body or any async function
   entered from C. That third kind answers FALSE to both of these questions, and it must: it completes by
   SETTLING A PROMISE rather than by handing a value back (JS_FlowResume's FLOW_BASE_ASYNC_CALL arm), its row
   was left the instant HTML §8.1.4.4 "Calling scripts"' run a module script Evaluate returned, and nothing it
   does advances a script sequence.
   A HOST THAT ASKED `!JS_FlowIsCall` WAS ASKING "IS THIS A PROGRAM" AND GETTING "IS THIS NOT A CALL", and the
   two answers differ for exactly that third kind — so an arm forked inside a module body read as the program of
   a row its parent had already left, left that row a SECOND time, and where its cursor was not already at the
   end SKIPPED the next row in silence. Ask the question you mean; both are one read of the same field, so they
   cannot come apart. */
JS_EXTERN int      JS_FlowIsProgram(const JSValue *flow);
/* An orphan take: a function object the running path can see whose body no call frame has begun, handed over with
   its declared formal parameter count, one body per take, because its consumer turns each into a flow. quickjs.c's
   orphan_cursor_take states the order. Two sources answer it, and each is a function of the flow's path.
   The list (JS_OrphanList*) is of the closures the path held as they were born, and is read with no walk. A walk
   (JS_OrphanWalk*) finds what the list does not hold: it is a resting pass over `reach`, the running flow's world
   (JS_FlowMark*, fed by the caller, owned by the walk), and keeps what it found. Each `Step` reads about `budget`
   entries, adding them to `*read`, and answers -1 when it rests, 1 when it handed a body to `visit`, 0 when nothing
   is left. After a 1 the same walk answers the next ask, as a walk begun there would, for as long as the asking
   flow itself has run nothing; other flows may run between two steps. `visit` must not allocate; `fn` is borrowed.
   `Free` ends a walk, and an ask it leaves unanswered counts as abandoned (JSOrphanWalkCost). */
/* A body with no closure of its own is handed over when an enclosing closure the reach marked has run in this
   timeline and holds it in its bytecode's constant pool: `nest` is then that constant's index and `fn` the
   enclosing closure, which the caller closes over with JS_OrphanNestClosure; `nest` is -1 when `fn` is the body's
   own closure. Such a body is taken only when no closure is left to hand over. */
typedef void JSOrphanVisitFn(JSContext *ctx, JSValueConst fn, int nest, int arg_count, void *opaque);
/* One cell of a nested body's environment that belonged to its enclosing call's frame (a parameter or a local),
   which no closure kept: the value the host binds there, owned, or JS_EXCEPTION. `name` is the binding's
   (JSClosureVar.var_name, borrowed) and `locator` the closure's JS_OrphanHash. */
typedef JSValue JSOrphanCellFn(JSContext *ctx, uint64_t locator, JSAtom name, void *opaque);
/* The closure of the body a take handed over as `nest` of the enclosing closure `enclosing`
   (JSOrphanVisitFn), as ECMA-262 §10.2.3 OrdinaryFunctionCreate would make it inside a call of `enclosing`,
   whose envRecord is that call's: a binding the enclosing closure holds is shared with it, and one of the call's
   own frame is a fresh cell holding `cell`'s answer. Its JS_OrphanHash is its body's folded with a nest marker,
   so a closure the page makes with its frame's real bindings is never named as this one. Owned; JS_EXCEPTION on
   OOM or when `cell` threw. */
JS_EXTERN JSValue JS_OrphanNestClosure(JSContext *ctx, JSValueConst enclosing, int nest, JSOrphanCellFn *cell,
                                       void *opaque);
typedef struct JSOrphanWalk JSOrphanWalk;
typedef struct JSFlowMark JSFlowMark;
/* `epoch` is the asking timeline's page epoch: how many times its page code has begun to run. A body a take of
   this timeline marked at an earlier epoch is a candidate again, since what it reaches is a function of the state
   that code wrote; one taken at this epoch is not, so one boundary hands each body over once. `drives` is how many
   drives its path has called: a further closure of an entered body is handed over only where it was made under that
   count (JS_ClosureSetDrives). */
JS_EXTERN JSOrphanWalk *JS_OrphanWalkNew(JSContext *ctx, JSFlowMark *reach, int64_t epoch, uint32_t drives);
JS_EXTERN int      JS_OrphanWalkStep(JSContext *ctx, JSOrphanWalk *w, uint64_t budget, uint64_t *read,
                                     JSOrphanVisitFn *visit, void *opaque);
JS_EXTERN void     JS_OrphanWalkFree(JSRuntime *rt, JSOrphanWalk *w);
/* The closures a path held at their birth, one per body, ordered once and shared by every path that continues it.
   `Extend` answers a list of `n` more closures `fns` over `older` (its reference taken, or NULL): `top` is the
   caller's holder, which must keep them and the older ones alive and which the list keeps a reference to.
   Its cost is the new closures and an amortized share of the older, a body that ran on the path leaving at a merge.
   `Top` is that holder (borrowed) and `Held` how many closures the list was given. */
typedef struct JSOrphanList JSOrphanList;
JS_EXTERN JSOrphanList *JS_OrphanListExtend(JSContext *ctx, JSOrphanList *older, JSValueConst top,
                                            const JSValueConst *fns, uint32_t n);
JS_EXTERN JSOrphanList *JS_OrphanListDup(JSOrphanList *l);
JS_EXTERN void          JS_OrphanListFree(JSRuntime *rt, JSOrphanList *l);
JS_EXTERN JSValueConst  JS_OrphanListTop(const JSOrphanList *l);
JS_EXTERN uint64_t      JS_OrphanListHeld(const JSOrphanList *l);
/* The running path's place in a list at page epoch `epoch`: `Take` hands the next body to `visit` and answers 1, or
   0 when none is left, adding the entries it read to `*read`. It serves while `Reads` answers that it was made for
   this list and epoch. One path's own: a fork shares the list and makes its own. */
typedef struct JSOrphanTaker JSOrphanTaker;
JS_EXTERN JSOrphanTaker *JS_OrphanTakerNew(JSContext *ctx, JSOrphanList *list, int64_t epoch);
JS_EXTERN bool           JS_OrphanTakerReads(const JSOrphanTaker *t, const JSOrphanList *list, int64_t epoch);
JS_EXTERN int            JS_OrphanTakerTake(JSContext *ctx, JSOrphanTaker *t, uint64_t *read, JSOrphanVisitFn *visit,
                                            void *opaque);
JS_EXTERN void           JS_OrphanTakerFree(JSRuntime *rt, JSOrphanTaker *t);
/* The timeline handle a bytecode function object was built under (JSTimeTravelHooks.timeline_handle), 0 for one
   built outside any flow or by a compile stint, JS_TIMELINE_UNPLACED for one a cross-session read built for no timeline of this session
   (JSFlowGraphCross.timeline_handle).
   `fn` must be an object with a bytecode body. */
JS_EXTERN uint32_t JS_FunctionTimeline(JSValueConst fn);
/* The stamp a creation made now carries, the one JS_FunctionTimeline answers for a function object built now: 0
   outside every flow and inside a compile stint. A host stamps its own creations with it (a DOM node), so a world
   reach can ask JS_MarkReaches of them. */
JS_EXTERN uint32_t JS_TimelineStamp(void);
/* The stamp of a closure a cross-session read built for no timeline of this session: no timeline continues it, so
   no orphan take or claim reaches it. */
#define JS_TIMELINE_UNPLACED UINT32_MAX
/* Whether `v` is a function object with a bytecode body: what JS_FunctionTimeline, JS_FunctionArgCount and
   JS_OrphanHash may be asked of. */
JS_EXTERN bool JS_FunctionHasBody(JSValueConst v);
/* The formal parameter count of a function object with a bytecode body (JSFunctionBytecode.arg_count), the
   count the orphan take hands over beside a body. */
JS_EXTERN int JS_FunctionArgCount(JSValueConst fn);
/* Where the page wrote `fn`, a function with a bytecode body, as Error.prototype.stack states a frame's place: its
   script, line and column, with the name the page's bytes give it (NULL for none). `name` and `script` are the
   caller's (JS_FreeCString). Answers 0 on allocation failure, with nothing to free. */
typedef struct { const char *name, *script; int line, column, params_n; } JSFunctionPlace;
JS_EXTERN int JS_FunctionPlaceRead(JSContext *ctx, JSValueConst fn, JSFunctionPlace *out);
/* The name of its formal parameter `i`, the caller's, or NULL for one with no name (a pattern). */
JS_EXTERN const char *JS_FunctionParamName(JSContext *ctx, JSValueConst fn, int i);
/* What the takes cost: `entries / walks` is the mean count of closures one walk lists, and
   `full_candidates / walks_full` the mean candidate population over the walks whose reach ended. An ask of a take is
   answered by a list, by a walk kept from an earlier ask, or by a walk of its own, so a host that counts its asks
   asserts the partition. Lifetime counts, `open` a gauge. */
typedef struct {
    uint64_t walks;            /* walks begun */
    uint64_t listed;           /* takes a path's list answered */
    uint64_t kept;             /* asks a walk answered past its first */
    uint64_t entries;          /* function objects with a body those walks' reaches marked */
    uint64_t walks_full;       /* …of which ended, having reached their whole world */
    uint64_t full_candidates;  /* candidates seen by THOSE walks only — see above for why not by all of them */
    uint64_t visible;          /* …of the entries, those the running timeline can see (a baseline closure or one
                                  its own path built), which is every entry but a cross-session read's unplaced */
    uint64_t abandoned;        /* asks a walk was freed before it answered */
    uint64_t open;             /* asks a walk has yet to answer: a gauge */
    uint64_t reached;          /* objects the walks' reaches of the running world marked */
    uint64_t nest_read;        /* constant-pool entries read under a reached enclosing closure that ran */
    uint64_t nest_takes;       /* takes that handed over a body through its enclosing closure (`nest` >= 0) */
    uint64_t more_takes;       /* takes that handed over a further closure of a body that ran or was taken here */
} JSOrphanWalkCost;
JS_EXTERN JSOrphanWalkCost JS_OrphanWalkCost(JSRuntime *rt);
/* HOW MANY OF THAT WALK'S TAKES CAME FROM ITS PREFERRED PASS — a body whose source resolved a network door's own
   entry name against the global object, which `JSConcolicHooks.global_named`'s answer is what decides. A host
   reading only how many orphans it drove cannot tell an order that FIRED from one whose preferred population was
   EMPTY, and those take opposite work. Lifetime, non-decreasing, and nothing in this engine branches on it. */
JS_EXTERN uint64_t JS_OrphanPreferredTakes(JSRuntime *rt);
/* HOW MANY DISTINCT SCRIPTS THE WALK HAS CHARGED A TAKE TO — the FAIRNESS half of that order's witness, and the
   one row that says whether the drives were spread or spent on one chunk. `orphansDriven` alone cannot: 179
   drives that all landed in one media library and 179 spread over a hundred chunks are the same number, and
   they are the difference between a run that learned nothing and a run that learned the page. Read it as a
   RATIO against the drive count and never alone — one script with a hundred drives is the monopoly this order
   exists to answer, and a hundred scripts with a hundred drives is it working.
   Lifetime, non-decreasing, and nothing in this engine branches on it. */
JS_EXTERN int      JS_OrphanScriptsDrawn(JSRuntime *rt);
/* COULD THE ORPHAN SET HAVE GROWN — the count of function objects this runtime has ever made. Creating one is
   the only event that can add to the set (running a body only marks it entered, taking one only marks it
   taken, collecting one only removes it), so a host that took the orphans at generation G from one timeline
   may skip that timeline's walk until this differs from G (a take answers per timeline). Compared for
   INEQUALITY only, so its wrap costs one redundant walk. */
JS_EXTERN uint32_t JS_OrphanGen(JSRuntime *rt);
/* …AND THAT ONE EVENT OFFERED AS IT HAPPENS, BECAUSE A GENERATION ONLY SAYS TO LOOK AGAIN. The counter above
   lets a host SKIP a walk it would have wasted; this lets it see a body no later walk can reach. The take
   enumerates the heap, so it can hand over only a body some live reference is holding — and a function object
   created by a nested declaration inside a call frame is released WITH that frame, which for an ordinary
   `function outer(){ function inner(){} … }` is the whole of its life. A host that can only look BETWEEN two of
   its own steps therefore sees such a body exactly when some other reference happens to outlive the frame,
   which is a fact about that host's schedule and not about the page.
   CALLED AT js_closure2, the one line every function object in this runtime passes through, with the closure
   COMPLETE — every cell of `var_refs` installed, so a hook that keeps the value may call it. It is handed every
   closure of a body that is not a program, entered or not: the closure belongs to the running timeline, which
   is owed its own closure whatever another timeline ran or took (a resumed drive waits for exactly that). `fn`
   is BORROWED and a hook that keeps it dups it.
   The answer is the mark the runtime raises the body's `entered` to: JS_BODY_TAKEN when the host scheduled
   this body, as a take does; JS_BODY_HELD when the host keeps this closure for a later take, which hands it
   over with its real cells while the constant-pool descent skips the body; JS_BODY_UNENTERED for nothing. */
typedef int JSOrphanBornFn(JSContext *ctx, JSValueConst fn, int arg_count, void *opaque);
JS_EXTERN void JS_SetOrphanBornHook(JSRuntime *rt, JSOrphanBornFn *hook, void *opaque);
/* Told when the top-level code of a script or a module fetched from `script_name` (no eval's, and no inline script's,
   which is named by its document) calls the function `fn` with an argument and `fn` enters for the first time in the running timeline. `ctx` is the
   program's realm. Everything is borrowed, and the hook runs none of the page's code. */
typedef void JSProgramCallFn(JSContext *ctx, JSValueConst fn, JSAtom script_name, void *opaque);
JS_EXTERN void JS_SetProgramCallHook(JSRuntime *rt, JSProgramCallFn *hook, void *opaque);
/* THE CROSS-SESSION NAME OF ONE ORPHAN'S BODY — what a host writes down so a LATER session can drive the same
   function again. A function object is a live heap reference and a position in the heap walk is a fact about one
   heap, so the locator is what the BUNDLE determines: the content digest of the script the body was compiled
   from and the body's position in it (line relative to the script's first, column). The script is named by its
   bytes, not its address, so one bundle served at two URLs names each body once; changed bytes name none of the
   old bodies. A position names a member because the bytes it indexes are immutable, which also separates the
   dozens of identical one-line bodies a minifier emits.
   It names the bytecode and JS_OrphanClosureName the closure, so two closures of one body hash the same; one
   JS_OrphanNestClosure made is named apart from every closure the page made. Allocation-free, so it may be called
   inside an orphan take's stint.
   `fn` must be an object with a bytecode body compiled by this runtime. */
JS_EXTERN uint64_t JS_OrphanHash(JSContext *ctx, JSValueConst fn);
/* The cross-session name of the closure itself, which a take hands over: JS_OrphanHash's for the first closure of its
   body the running path made (a closure's creation ordinal is a function of the path), and that name folded with the
   ordinal for a later one. Allocation-free. */
JS_EXTERN uint64_t JS_OrphanClosureName(JSContext *ctx, JSValueConst fn);
/* The spelling of the cross-session names this engine composes (JS_OrphanHash's locator, and the creation names
   JS_CreationName folds from it), which a host writes beside every name it persists, so a name composed under
   another spelling is refused whole rather than met as a name no value has. 4: a creation site folds the builtin
   the page's code called there; 3: a creation ordinal counts its own tag and site; 2: the script's content digest and the body's position in it, with one ordinal count per flow;
   1 (never written down): the script's address, position and body text. */
#define JS_ORPHAN_LOCATOR_SPELLING 4
/* WHERE THE PAGE'S OWN CODE IS STANDING, as a CALL SITE rather than as a body — the locator above folded over
   the nearest bytecode frame's body PLUS the source line and column of the opcode that frame is standing at, so two calls
   in one minified function are two names where JS_OrphanHash gives them one. Answers about the nearest frame
   with a bytecode body, walking outward past call roots, because a C function this engine runs on the page's
   behalf is doing it FOR the page code beneath it — a DOM mutator, a coercion, a codec.
   IT RETURNS WHETHER A PAGE FRAME IS STANDING AND WRITES WHICH SITE, and those are two questions on purpose.
   "No page frame at all" is the whole of HOST TIME and of the initial parse — a large population and a
   meaningful one — so a reserved hash for it would seat that population on a value a real site can also fold
   to, and nothing downstream could separate them. A caller that ignores the return cannot read `*out`.
   It allocates no JS value. The position is read from the body's pc2line table, decoded on the first ask of a
   body and binary-searched after, so it is a fact of the page's bytes and the same under every build. */
JS_EXTERN int JS_RunningSiteHash(JSContext *ctx, uint64_t *out);
/* A creation name for a value the host makes on the page's behalf (an element a DOM mutator or a fragment parse
   creates) under the class tag `tag` (two characters, static): its creation site (JS_RunningSiteHash's, folded with
   the builtin the page's code called there) and the flow's next ordinal of that tag and site, the two halves
   JS_CreationName composes for a closure or a plain object. Answers 1 and writes both when a page frame stands and
   the host minted an ordinal; 0 at host time, in a compile stint, or under a host that mints none. */
JS_EXTERN int JS_MintCreation(JSContext *ctx, const char *tag, uint64_t *site, uint32_t *ord);
/* The call path the page's code is standing on: JS_RunningSiteHash's (body, position) pair for every bytecode frame
   on the stack, innermost first, folded into one name, so one write reached through two callers is two names
   where JS_RunningSiteHash gives it one. Answers how many frames it folded, 0 at host time, and writes `*out`
   only when that is nonzero. While an import()'s load job runs it answers that call's path, since the load is
   the call's request. It allocates no JS value, and is the same under every build for JS_RunningSiteHash's reason. */
JS_EXTERN int JS_RunningCallPathHash(JSContext *ctx, uint64_t *out);
/* The source text of the function the nearest page frame runs, when it was compiled under `script_name`, with its
   length in `*len`; NULL at host time or for a body of another script. Borrowed while that frame stands. */
JS_EXTERN const char *JS_RunningPageSource(JSContext *ctx, const char *script_name, size_t *len);
/* The same of `fn`, a function with a bytecode body (JS_FunctionHasBody). Borrowed while `fn` lives. */
JS_EXTERN const char *JS_FunctionSource(JSContext *ctx, JSValueConst fn, const char *script_name, size_t *len);
/* The request-site census, a measurement of reach and never an order or a result. A site is an OP_get_var in
   final bytecode whose spelling `JSConcolicHooks.global_named` or `.global_member_named` claimed as a door's
   entry (`fetch`, `window.fetch`), so dead code holds none. It cannot see a member door (`navigator.sendBeacon`,
   an element's `src`), a computed or optional-chain spelling, or a name only a `with` call reads; a binding
   that shadows the global still counts. `compiled` and `hit_ever` are lifetime counts over every body this
   runtime compiled. The rest are gauges over live bodies at one instant, `sites == hit + skipped + unrun`:
   `skipped` are unreached sites in bodies some flow ran, `unrun` sites in bodies none ran (a scheduled orphan
   not yet driven among them). A body compiled twice holds two sets of sites, and source not yet compiled (a
   later script, an unloaded chunk) holds none. */
typedef struct {
    uint64_t compiled, hit_ever;
    int64_t bodies, bodies_ran, sites, hit, skipped, unrun;
} JSNetSiteCensus;
JS_EXTERN void     JS_NetSiteCensus(JSRuntime *rt, JSNetSiteCensus *out);
/* Where a parked flow stands relative to those sites. `frames` counts the frames on its stack that execute a
   body and hold a pc; `frames_ahead` those whose body holds an unreached site at or after that pc;
   `top_ahead` says the deepest counted frame is one, and `top_bytes` is its bytecode distance to that site.
   Forward and within one body: a site behind the pc that a loop revisits, or inside a callee, is not seen.
   An async generator's own deepest frame is skipped, so its caller reads as the deepest. A flow with no
   frame (between units, or holding only parked continuations) reads all zero. */
typedef struct {
    int frames, frames_ahead, top_ahead;
    uint32_t top_bytes;
} JSNetSiteAhead;
JS_EXTERN void     JS_FlowNetSiteAhead(const JSValue *flow, JSNetSiteAhead *out);
/* The name of an intrinsic of this realm, for what JS_OrphanHash cannot name: no page created `Array.prototype`.
   An intrinsic is a singleton of its realm, so the slot it occupies (the per-realm class_proto/class_ctor arrays,
   the global object, a well-known symbol below JS_ATOM_END) is its whole name, fixed at the class's definition.
   A builtin a function list defines is named by its definition, its home's name and the entry
   (`%Array.prototype.push%`, `%globalThis.Math.max%`, `get %Node.prototype.firstChild%`), fixed when the entry
   is instantiated. Text, not a hash: the name is spent as an operand's identity and as its display shape, and a
   shape must separate what the identity separates. The spelling is ECMAScript §6.1.7.4 Well-Known Intrinsic
   Objects notation. Allocation-free and side-effect-free (no accessor or Proxy trap runs), so a caller with no
   flow base under it may ask. `v` is borrowed. Returns snprintf's length, which the caller checks against its
   buffer, or -1 where `v` is not an intrinsic of this realm (no name, never an error). */
JS_EXTERN int      JS_IntrinsicName(JSContext *ctx, JSValueConst v, char *buf, size_t buf_size);
/* JS_IntrinsicName over every realm of `ctx`'s runtime: an intrinsic of the realm that holds it, qualified by that
   realm's creation ordinal (`%Function.prototype.apply%@rl7`) where a flow made the realm, so another realm's
   builtin has a name one realm's would not share. A realm made outside any flow names its intrinsics only to itself. */
JS_EXTERN int      JS_IntrinsicNameAny(JSContext *ctx, JSValueConst v, char *buf, size_t buf_size);
/* The longest name the above can compose, so a caller's buffer cannot truncate one: a slot's name is `%` + one
   registry name + at most `.prototype` + `%` (a _Static_assert in quickjs.c ties it to the atom-spelling
   buffer), and a builtin's definition name is asserted to fit where js_def_name composes it. A shortened name is
   two intrinsics under one key. */
#define JS_INTRINSIC_NAME_MAX 160
/* THE NAME OF A SYMBOL THE PAGE REGISTERED — the THIRD name source, for the one value JS_IntrinsicName above
   refuses by name: a `Symbol.for` symbol belongs to a registry that is not this realm's, and its name is the
   key the PAGE registered it under.
   IT IS PAGE-CREATED AND NEEDS NO ORDINAL BESIDE IT, which is what separates it from a creation SITE. A site
   is 1:N with the values made there, so a site alone names a SET and a constraint about one member would
   refine a branch over another; §20.4.2.4 "Symbol.for ( key )" step 4's loop over the GlobalSymbolRegistry
   returns the EXISTING symbol for a key already in it and only step 7 appends a new record, so a key denotes
   exactly one symbol and is its whole name. In this engine that List is the ATOM TABLE, so the 1:1 is a fact
   about this heap and not only about the standard's model.
   REPRODUCIBLE BY THE REPLAY A RESUMED FLOW PERFORMS, which is the requirement rather than
   uniqueness-in-a-heap: the key is text the page's own bytes produced, so a replay registers under the same
   key and reaches the same symbol. Not an address, which is reused, and not a position in the atom table.
   ALLOCATION-FREE and side-effect-free: the atom struct is the key's string, so the answer is a refcount bump,
   no property is read and no trap runs — which is what lets a caller with no flow base under it ask at all.
   Returns the key as a String, OWNED by the caller, or JS_UNDEFINED where `v` is not a registered symbol —
   the same "no name" answer JS_IntrinsicName's -1 is, and never an error. It is the value §20.4.2.8
   "Symbol.keyFor ( symbol )" returns, reached without running a builtin. `v` is BORROWED and may be any
   value. */
JS_EXTERN JSValue  JS_SymbolRegistryKey(JSContext *ctx, JSValueConst v);

/* A PAGE-CREATED VALUE'S CREATION NAME — the FOURTH name source, and the first one that is 1:N with its own
   site and therefore needs an ordinal beside it.
 *
 * IT IS ONE NAME SOURCE OVER SEVERAL CLASSES, AND THE SITE IS THE PART THAT DIFFERS. Every class it names is
 * named (SITE, ORDINAL) out of one ordinal mechanism; what a value is 1:N with is decided by what CREATED it,
 * so the site composer is per class and the class namespace rides the name — `fn@` for a closure, `re@` for a
 * RegExp — which is what keeps two classes clear of one constraint key under one caller-side tag. The class
 * question is THIS function's: a caller that had to ask it would be keeping a list of classes in a file that
 * cannot tell a bound function from a Proxy, which is the whole reason this exists beside JS_OrphanHash.
 *
 * A CLOSURE the page's own code created. Its SITE is JS_OrphanHash's body locator — (script content,
 * position), already composed and already this engine's one spelling of "which body" — and that alone is NOT
 * a name, because a body is 1:1 with its position while a CLOSURE is not: a factory called three times is one
 * locator and three functions, and a name shared by three closures would have one call's constraint refine
 * another's branch.
 *
 * A REGEXP the page created. Its SITE is the TEXT THE PAGE WROTE — the pattern's code units and the flag word
 * — which is reproducible by the replay a resumed flow performs for the reason a registered symbol's key is.
 * That alone is not a name either, and §22.2.8.1 "lastIndex" is why: the property it defines on every instance
 * "shall have the attributes { [[Writable]]: true, [[Enumerable]]: false, [[Configurable]]: false }", so
 * `r.lastIndex = 5` is observable on one of a pair of identically-spelled RegExps and not on the other
 * whatever their flags are — and a RegExp is an ordinary object besides, on which a page may set own
 * properties and for which `r1 === r2` is false. Source-and-flags names a SET.
 *
 * So the ordinal is the other half, from the host (JSConcolicHooks.mint_ordinal): the creating flow's count of
 * the name's tag and site, minted once at creation (a RegExp's when its source is attached, the first moment its
 * site exists) and carried on the object for life. At creation is what makes the name sound across a fork: a
 * value is flow-private when created (JS_SetFlowGen's generation), so its ordinal came from the one flow that
 * could have been running, two siblings minting ordinal k mint it for values neither sees, and a value created
 * before a fork carries the common prefix's name in both arms. Naming at the ask would let two arms stamp one
 * shared value from two counts, the loser minting a name the winner had spent.
 *
 * WHAT IT REFUSES is what JS_OrphanHash and JS_IntrinsicName refuse, unchanged — the live address, which
 * js_malloc REUSES and which no park carries, and any index into a set allocation order decides. What is
 * required is not uniqueness-in-a-heap but REPRODUCIBILITY BY THE REPLAY a resumed flow performs, and both
 * halves have it: the locator is a fact about the bundle, and the ordinal is a fact about the executed prefix,
 * which a replay reproduces by reproducing the prefix.
 *
 * IT ANSWERS ABSENT RATHER THAN ASSERTING, WHICH IS THE WHOLE DIFFERENCE BETWEEN IT AND JS_OrphanHash. That
 * function is handed only values JS_OrphanWalkStep chose and DCHECKs on anything else; this one is handed every
 * operand of every comparison a page makes, so a C function, a bound function and a Proxy reach it as ordinary
 * input — `arr.some(f.bind(this))` is not a defect and an assert here would be a page-held abort switch on it.
 * -1 is "this engine has no creation name for this value", the same answer JS_IntrinsicName's -1 is, and it is
 * also the answer when no host installed mint_ordinal at all.
 *
 * IT IS TEXT AND NOT A HASH for JS_IntrinsicName's reason: the solver spends a name TWICE, once as an
 * operand's IDENTITY and once as its DISPLAY SHAPE, and a shape must separate every pair of operands the
 * identity separates. `buf`/`buf_size` are the caller's and the return is snprintf's — the length that WOULD
 * have been written, so a caller checks it against its own buffer rather than trusting a silent truncation. */
JS_EXTERN int      JS_CreationName(JSContext *ctx, JSValueConst v, char *buf, size_t buf_size);
/* Why JS_CreationName answers absent for `v`, from the same class question: not an object, a class with no site
   composer, a RegExp not yet attached to its pattern, or a composer whose ordinal is 0 (a value made in a compile
   stint, a realization, a fork's assembly or at host time; js_mint_creation_ord). `*tag` is the composer's class
   tag where there is one (borrowed, static), else NULL. JS_CREATION_NAMED where it has a name. */
typedef enum JSCreationAbsence {
    JS_CREATION_NAMED,
    JS_CREATION_ABSENT_NOT_OBJECT,
    JS_CREATION_ABSENT_NO_COMPOSER,
    JS_CREATION_ABSENT_UNBUILT,
    JS_CREATION_ABSENT_NO_ORDINAL,
} JSCreationAbsence;
JS_EXTERN JSCreationAbsence JS_CreationNameAbsence(JSContext *ctx, JSValueConst v, const char **tag);
/* A 3-character class tag (`fn@`, `re@`) + 16 hex digits of site + `#` + a 32-bit decimal ordinal + NUL = 31;
   rounded up, and asserted at the one join every composition passes through, so a caller sized by it cannot
   truncate and a class added with a longer tag fires rather than sharing a prefix with its neighbour. A
   TRUNCATED creation name is two values under one constraint key, which is the exact collision the ordinal
   exists to prevent. */
#define JS_CREATION_NAME_MAX 40
/* A RegExp's value as the algorithms that take one read it, where that is its two slots: the String
   `/<[[OriginalSource]]>/<[[OriginalFlags]]>`, the flags in §22.2.6.4 get RegExp.prototype.flags' order. The
   matcher is compiled from the two (§22.2.3.3 RegExpInitialize ( obj, pattern, flags )), so two objects of one
   name are one question to every built-in of the RegExp protocol. `*stateful` is whether the flags hold `g` or
   `y`: then lastIndex decides where the match starts (§22.2.7.2 RegExpBuiltinExec ( regexp, string ) steps 2 and
   7) and is part of the value, which the name does not hold. JS_UNDEFINED where `v` is no initialized RegExp, or
   one whose protocol reads more than the slots: an own property besides lastIndex, or anything but this realm's
   original %RegExp.prototype% members above it. Owned; `v` is borrowed. Reads own slots only, so no page code
   runs. */
JS_EXTERN JSValue  JS_RegExpValueName(JSContext *ctx, JSValueConst v, int *stateful);
/* A document's root module, in two entries. JS_FlowCompileModule is 16.2.1.7.1 ParseModule under
   JS_FlowCompileStep's contract (the same driver, budget hook and carrier slot, which JS_FlowCompileDrop
   releases): 1 with `*pmod` the module record, owned by the caller; 0 with the parse parked in `*pcompile`, so
   call again with the same arguments; -1 with the SyntaxError pending. A `pcompile` of NULL declines the rest.
   `eval_flags` threads JS_EVAL_FLAG_STRICT and JS_EVAL_FLAG_INLINE_SCRIPT; the source and the filename are
   borrowed for the whole compile.
   JS_FlowEvalModuleRecord loads, links and evaluates a record in the running flow: 1 with `*pev` the evaluation
   promise, owned by the caller; -1 with the exception pending. `mod` is borrowed, and one record serves every
   flow that evaluates it. */
JS_EXTERN int      JS_FlowCompileModule(JSContext *ctx, const char *src, size_t len, const char *filename,
                                        int eval_flags, JSValue *pmod, void **pcompile);
JS_EXTERN int      JS_FlowEvalModuleRecord(JSContext *ctx, JSValueConst mod, JSValue *pev);
/* The running world's module map (HTML §8.1.4.2 fetch a single module script, steps 5 and 13), for a root the
   embedder fetched by its address: JS_ModuleMapGet answers the record the map holds under the specifier `name`
   (owned) or JS_UNDEFINED; JS_ModuleMapSet enters `mod` (borrowed) under its name, which the map must not hold.
   A record enters a world's map only by that world's own load, so an inline root, which no fetch obtained, is
   never entered. */
JS_EXTERN JSValue  JS_ModuleMapGet(JSContext *ctx, const char *name);
JS_EXTERN void     JS_ModuleMapSet(JSContext *ctx, JSValueConst mod);
/* 1 = suspended (preempted), 0 = completed. *pres receives the program's COMPLETION VALUE (or JS_EXCEPTION) on
   completion, JS_UNDEFINED while suspended — a script's completion value is part of its completion, so it is not
   optional: pres==NULL is a DCHECK, never a licence to discard the value the program produced. */
/* JS_FlowResume's third answer. 0 = completed (the caller frees the flow), 1 = suspended (the caller resumes it
   later), and this = the flow's base has been HANDED OFF and is no longer the caller's to free. It happens when
   a base registers itself as a continuation somewhere else — a module body reaching a top-level await moves its
   state onto the awaited promise's reaction — so the scheduler must forget the flow WITHOUT tearing it down. */
#define JS_FLOW_DETACHED 2
JS_EXTERN int      JS_FlowResume(JSContext *ctx, JSValue *flow, JSValue *pres);
JS_EXTERN void     JS_FlowFree(JSContext *ctx, JSValue *flow);
/* ASK THE RUNNING FLOW FOR THE THREAD. Raises the YIELD REQUEST the interpreter polls at EVERY opcode boundary,
   so the flow reaches a suspend point at the very next opcode it executes — in straight-line code, inside a
   getter, inside a callback, inside a direct `eval`, in a body with no loop and no branch. WHERE a flow may
   suspend is a property of the engine and nothing about the page's bytecode shape gates it; this is the call the
   scheduler makes when the answer to "should this flow still hold the thread" has changed and only the scheduler
   knows it: the cooperative quantum expiring, a rank change (an emit, a fork landing on the frontier, a flow
   blocking on a host request), RAM pressure, a cross-instance read.
   It does NOT decide to park — it makes the question askable. The poll clears the request and asks
   JSFlowControlHooks.preempt (kind JS_PREEMPT_HOST), which is where the ONE policy lives.
   Idempotent, cheap, and LOSSLESS: a request nothing consumes (raised while no flow is running, or while a C
   builtin holds the thread) is answered at the next opcode whenever that is, and answering it late costs one
   declined hook call. Per-thread, like the flow base it is about. */
JS_EXTERN void     JS_RequestFlowYield(void);
/* Feature-engagement counters (anti-fake-green): requested = yield polls where the policy asked to park; fired =
   actually parked+rebuilt. requested>fired iff the feature is gated somewhere (nested async/generator activation). */
JS_EXTERN void     JS_FlowPreemptStats(uint64_t *requested, uint64_t *fired);
/* LIVE STEP MACHINES — the runtime's census (see JSStepHdr.census_prev). Every continuation-holding builtin a
   flow is currently suspended inside has one, and a machine nothing finishes is memory JS_ComputeMemoryUsage
   cannot name: a step state is plain js_malloc'd bytes, so it lands in the residual the @HEAP line calls
   `unattributed` with nothing to say what it is. Reported beside that residual for exactly that reason. */
JS_EXTERN int      JS_StepMachineCount(JSRuntime *rt);
/* LIVE HEAP CALL FRAMES — the trampoline's own stack (TrampFrame + its frame buffer), which is the OTHER thing
   JS_ComputeMemoryUsage cannot name and by far the larger of the two: a parked flow IS a suspended chain, so a
   frontier of parked flows holds one of these per suspended call. Reported beside `unattributed` so a run can
   tell a deep-but-live frontier from a chain nothing unwound. */
JS_EXTERN int      JS_TrampFrameCount(JSRuntime *rt);


/* DRIVE-TO-COMPLETION detector: total sites where a coroutine body ran to completion instead of suspend/resume on
   the tramp chain (a generator/async body driven off-tramp). 0 across a test262 corpus = pure suspend/resume. */
JS_EXTERN uint64_t  JS_DriveToCompletionCount(void);
JS_EXTERN uint64_t  JS_SyncDriveToCompletionCount(void);

/* THE PUMP. A flow that preempts inside job-driven code (an async-generator body) parks instead of re-queuing
   behind the job FIFO — re-queuing lets other microtasks run first and CHANGES observable interleaving. The
   host must resume parked flows BEFORE draining a job, so a forced preempt stays transparent to ordering:
   while (JS_ResumeParkedFlow(rt, &completion)) ;  then run one job.
   HOW MANY MAY BE PARKED AT ONCE IS NOT A NUMBER THE ENGINE PICKS. The record used to be a single struct on the
   JSRuntime and a second park aborted; a step reaches as many bases as it reaches, both in a ROW (a host drain
   settling several fetch replies, each its own call root) and NESTED (an async completion settling its promise
   while the reaction that resumed it is still on the C stack). The record now lives on the base it suspends and
   the runtime holds only their ORDER, oldest first — which is the transparency contract as a data structure,
   since continuations then resume in the order they would have completed had no preempt fired. The `while` above
   is unchanged: it always was the drain, and it now has more than one thing to drain. */
typedef void JSFlowParkFn(JSContext *ctx, void *opaque);
/* …AND HOW TO RELEASE THE SAME REFERENCE WITHOUT RUNNING THE BODY. The park OWNS its continuation: every park
   site takes a reference and only the resume discharges it, so an embedder that tears a flow down — or pages it
   out to a cold tier, where a recipe replays the WORK and frees none of the MEMORY — had no way to give it back
   and dropped the last pointer to an activation and its whole heap call chain. Recorded BESIDE the resume so
   each site states how its own reference is released next to where it takes it; the alternative is one disposer
   that compares `fn` against the known park functions, which is a table that must be edited every time a fourth
   site parks and is silently wrong until someone notices. */
typedef void JSFlowParkFreeFn(JSContext *ctx, void *opaque);
/* Parking is the ENGINE's, never an embedder's: a park is a property of a suspended flow BASE, and a base is
   not a thing outside quickjs.c can hold. There is no JS_ParkFlow — what a host has is the drain below. */
JS_EXTERN bool     JS_HasParkedFlow(JSRuntime *rt);
/* Whether the pump has a member to resume: a parked member that does not spin (JS_STEP_SPIN). A member that spins
   stays parked, and is cloned and carried with the set, but its task has stopped. JS_ParkedFlowSpins answers
   whether a member spins on `key` (any key for 0); JS_EndParkedSpin ends the one spin named `key`, after which
   the pump resumes that member in its order. */
JS_EXTERN bool     JS_HasRunnableParkedFlow(JSRuntime *rt);
JS_EXTERN bool     JS_ParkedFlowSpins(JSRuntime *rt, int64_t key);
/* The key of the `i`th spinning member, in park order, 0 past the last. */
JS_EXTERN int64_t  JS_ParkedSpinKey(JSRuntime *rt, int i);
JS_EXTERN void     JS_EndParkedSpin(JSRuntime *rt, int64_t key);
/* IS ANY JS ACTIVATION ON THIS THREAD RIGHT NOW — the runtime's current stack frame, exported because nothing
   outside the interpreter can otherwise tell engine code running BETWEEN a flow's tasks from engine code the
   page called into. A flow's own suspended-frame handle answers neither question: it is NULL while a queued
   job's callback runs, so a consumer that read it would call a builtin invoked from a promise reaction
   "between tasks" — and a sibling built on that belief resumes at a scheduler step that will never re-reach
   the ask. */
JS_EXTERN bool     JS_HasActivation(JSRuntime *rt);
/* RESUME THE PARKED CONTINUATION, AND HAND BACK ITS COMPLETION — `*pres` is JS_UNDEFINED for a normal one and
   JS_EXCEPTION with the throw still live in the context for an abrupt one, which is JS_FlowResume's `pres`
   contract and deliberately the same one: a parked continuation IS a piece of a flow, so it completes the way a
   flow completes, and one contract read at two entries is what stops a host from handling only the entry it
   happened to think of. Returns false (and writes JS_UNDEFINED) when no member is runnable.
   IT IS A PARAMETER BECAUSE THE COMPLETION USED TO HAVE NOWHERE TO GO. `JSFlowParkFn` returns void, so every
   park site left its abrupt completion standing in `rt->current_exception` and relied on prose — "the pump's
   caller reads it from the context" — to name a reader that one host did not have. That slot is per-RUNTIME
   while a completion is per-EVALUATION (ECMA-262 §6.2.4 The Completion Record Specification Type; §5.2.4.3
   Shorthands for Unwrapping Completion Records: "?" propagates an abrupt completion TO THE CALLER), so a throw
   left in it outlives the evaluation that produced it and is found by whatever the scheduler runs next — under
   an interleaving host, a different flow's timeline entirely. Taking it here is what makes the slot empty
   again at the one boundary where it can be.
   The read is done ONCE, by the pump, rather than by each park site: a fourth site that forgot would report a
   normal completion over a live throw, which is the exact defect this parameter exists to make impossible. */
/* `prealm`, where not NULL, is given the realm of the function the continuation is a call of, whose global an
   uncaught throw is reported for (Web IDL "invoke a callback function"). */
JS_EXTERN bool     JS_ResumeParkedFlow(JSRuntime *rt, JSValue *pres, JSContext **prealm);
/* A PARKED FLOW IS A PIECE OF ONE FLOW'S TIMELINE, so a host that INTERLEAVES flows must carry them with the
   flow rather than leave them in the runtime. Each continuation owns a suspended async activation and resumes
   under that flow's COW delta; a scheduler that switched to a sibling and resumed one there would run it
   against the wrong heap, and one that simply left it behind would DROP it — the one thing the frontier may
   never do. So the switch takes them out and the switch back puts them in, exactly as the delta and the
   decision cursor swap.
   THE UNIT IS THE SET, and it is the set for the same reason the record moved onto the base: a flow may have
   parked several within one step, and a take that moved only the first would leave the rest in the runtime for
   whichever flow ran next — both failure modes above, applied to all but one. The handle is opaque and carries
   its own order; NULL means "no parks", which is what an empty set and an absent one both are. A host that runs
   ONE flow (run-test262) needs neither: it drains before anything else runs. */
JS_EXTERN void    *JS_TakeParkedFlows(JSRuntime *rt);
JS_EXTERN void     JS_PutParkedFlows(JSRuntime *rt, void *parked);
/* …AND THE SET THAT WILL NEVER RUN, released through each member's own disposer — a flow the host tears down or
   pages out to the cold tier. It is the ONLY way a park ends without being resumed: the base teardowns assert
   that no park still names them, so a flow released around this leaves the pump's order pointing into freed
   memory. Takes the handle a JS_TakeParkedFlows returned and empties it. */
JS_EXTERN void     JS_FreeParkedFlows(void *parked);
/* …AND THE SET AN ARM GETS, which is the OTHER half of the frame snapshot below. A flow suspended inside a
   PROGRAM forks by cloning its frame (JS_FlowClone); a flow suspended inside a JOB holds its job's part of the
   suspension as parked continuations (beside a frame waiting at a microtask checkpoint, if any), so an arm
   of it clones THOSE. Returns a detached ring in the same currency the take does, for the flow that is switched IN (its
   parks are in the runtime, not on it): put it on the arm, and the arm's switch-in hands it to the pump.
   ONE PARK PER ARM: each member is a clone parked on its own record, and the source set is left untouched —
   a park is one activation's one resume point, so two records naming one activation resume it twice and the
   second rebuilds a frame the first already freed. NULL when the runtime holds no parks. */
JS_EXTERN void    *JS_CloneParkedFlows(JSContext *ctx);
/* The same for a set held off the runtime (a JS_TakeParkedFlows handle, left untouched). */
JS_EXTERN void    *JS_CloneParkedFlowsOf(JSContext *ctx, void *parked);
/* A branch fork's arm of a running job: `clone`, the fork's JS_FlowClone of the running base, parked on the record
   that base's own park site writes (a promise reaction's call root, an async call's resume) and appended at the
   tail of `parked` (a detached ring, or NULL), which is where the parent's preempt would park the job. Takes
   `clone`; returns the ring. */
JS_EXTERN void    *JS_FlowParkArm(JSContext *ctx, void *parked, JSValue *clone);
/* Whether `flow` (NULL: none) is the base activation running on this thread, the one a branch fork clones. */
JS_EXTERN bool     JS_FlowIsRunningBase(const JSValue *flow);
/* Frame-snapshot fork: deep-copy a SUSPENDED flow into an INDEPENDENT clone that resumes from the same point.
   No fallback — an un-built frame shape (deep tramp chain / live closures) crashes loud. */
JS_EXTERN JSValue *JS_FlowClone(JSContext *ctx, JSValue *flow);
/* What a parked flow's own heap is: the objects reachable from its roots that were born after `floor` (its fork
   generation), which no sibling shares and which a serialized delta would have to write. The walk stops at an
   object born at or before `floor` (shared with a sibling, or gen-0 baseline) and at function bytecode (code,
   named by its script), counting each distinct stop. A stashed heap-frame chain (tramp_top) is counted, and
   walked as the collector's own mark walks it. Begin, feed roots, End; not reentrant. The walk's own storage is
   host memory; a refused growth stops the walk and `refused` says so, the counts then describing a prefix. */
typedef struct {
    long priv_objs, priv_bytes, priv_strings, priv_string_bytes;
    long shared_born, baseline, bytecode;
    long cells, coros, coro_slots, tramp_frames, parks;
    bool refused;
} JSFlowReach;
JS_EXTERN void JS_FlowReachBegin(JSContext *ctx, uint32_t floor);
JS_EXTERN void JS_FlowReachValue(JSValueConst v);
JS_EXTERN void JS_FlowReachFrame(JSValue *frame);
JS_EXTERN void JS_FlowReachParked(void *parked);
JS_EXTERN void JS_FlowReachEnd(JSFlowReach *out);
/* A world's reach: every GC object reachable from the roots a host feeds, over the collector's own edges
   (mark_children), walked in stints that may rest between them; an orphan take (JS_OrphanWalkStep) steps it.
   Unlike JS_FlowReach it stops at nothing. Roots are fed after `New` and before the first step: a value, a
   suspended frame (a JS_FlowNew or JS_FlowClone handle), a parked ring, the runtime's own parks (the switched-in
   flow's) or a realm. The walk describes the world as it stood at the feed, so the caller begins again when
   anything of that world ran since, and an object of it cannot be freed meanwhile. The runtime's memory: a
   refused growth sells through the refusal edge, and is fatal where nothing is left to sell. */
/* The first of the interpreter's one-activation hand-off slots that still holds something, by name, or NULL when
   every one is drained: each realm's parked import capability, module load result, deferred iterator closes and
   keyed-operation unwind, and the runtime's pending exception, backtrace latch, standing frame chain (which a
   backtrace walks), untaken suspension record
   (JS_TakeSuspension), promise-hook parent link and import() load call path. Each is filled and drained
   within one activation, so none may be held where a flow is switched; a host asserts this at its switches. */
JS_EXTERN const char *JS_HandOffHeld(JSRuntime *rt);
JS_EXTERN JSFlowMark *JS_FlowMarkNew(JSRuntime *rt);
/* Names the holder of the roots fed next, which a dev build's assert over a marked object prints as the start of
   its retaining path. `label` is borrowed for the reach's life. */
JS_EXTERN void JS_FlowMarkLabel(JSFlowMark *m, const char *label);
JS_EXTERN void JS_FlowMarkValue(JSFlowMark *m, JSValueConst v);
JS_EXTERN void JS_FlowMarkFrame(JSFlowMark *m, void *frame);
JS_EXTERN void JS_FlowMarkParked(JSFlowMark *m, void *parked);
JS_EXTERN void JS_FlowMarkRuntimeParks(JSFlowMark *m);
JS_EXTERN void JS_FlowMarkRealm(JSFlowMark *m, JSContext *realm);
JS_EXTERN void JS_FlowMarkFree(JSFlowMark *m);
/* Whether the walk whose edge function is `mark_func` reaches a host creation stamped `stamp` (JS_TimelineStamp at
   its making): a collection reaches every creation, a world reach only one its running timeline continues, since
   another timeline's creation is no part of the world it walks, as a closure of one is not (JS_FunctionTimeline).
   A host mark hook asks it of each record it lists for several timelines at once, such as a realm's DOM wrappers. */
JS_EXTERN bool JS_MarkReaches(JS_MarkFunc *mark_func, uint32_t stamp);
/* The world reaches not yet freed and the bytes their visited sets and work stacks hold, both gauges. */
JS_EXTERN void JS_FlowMarkCensus(JSRuntime *rt, uint64_t *live, uint64_t *bytes);
/* The live JS objects by birth: gen 0 (baseline, named across a session boundary by what made it) and born
   since (a serialized frontier writes each once), with the census's own byte estimate. A walk of the GC list. */
JS_EXTERN void JS_FlowGenCensus(JSRuntime *rt, long *gen0_objs, long *gen0_bytes, long *born_objs, long *born_bytes);
/* The pre-boot baseline sealed, once per runtime, before the first flow: every object, closed cell, function body
   and realm born at generation 0 and live now takes a name, its ordinal in the runtime's object list plus one,
   which a later process of the same build sealing the same inputs gives the same object, and every symbol live now
   that no build predefines takes one too, its ordinal among them in atom-table order. Answers a digest of the
   sealed state (each named thing's kind, class, prototype, extensibility, own keys with their attributes and
   values, a body's code, by content, with a named thing as its name, and each symbol's description and index), so
   two seals that agree on it agree on every name. A name dies with its object.
   Named residual. Not covered: a host record's bytes (a class's opaque record) are not in the digest. Next diff
   builds: each record folded by its JSRecordLayout, a named pointer as its name. Absence shows as: a same-build
   resume over a baseline whose host records differ while its objects agree. */
JS_EXTERN uint64_t JS_BaselineSeal(JSRuntime *rt);
/* `v`'s baseline name, 0 when it has none (not an object, cell, body or realm, born after the seal, or dead). */
JS_EXTERN uint32_t JS_BaselineName(JSRuntime *rt, JSValueConst v);
/* A PARKED FLOW'S PRIVATE GRAPH AS BYTES: the objects reachable from `roots` that were born after `floor`, written
   by content, with every object born at or before it and every string held as a counted anchor the graph keeps
   (in a session, the live shared state and an immutable string are their own names). JS_FlowGraphRead rebuilds the roots into `roots` (n of them, as written)
   over fresh objects that resolve each anchor to the object it names, so writing the rebuilt roots again gives
   the same bytes and the same anchors. A class or value the writer has no body for is a DFAIL naming it. */
typedef struct JSFlowGraph JSFlowGraph;
JS_EXTERN JSFlowGraph *JS_FlowGraphWrite(JSContext *ctx, const JSValueConst *roots, int n, uint32_t floor);
JS_EXTERN int JS_FlowGraphRead(JSContext *ctx, const JSFlowGraph *g, JSValue *roots);
JS_EXTERN size_t JS_FlowGraphBytes(const JSFlowGraph *g, const uint8_t **bytes);
JS_EXTERN uint32_t JS_FlowGraphAnchors(const JSFlowGraph *g, const JSValue **anchors);
JS_EXTERN void JS_FlowGraphFree(JSContext *ctx, JSFlowGraph *g);
/* The same over a flow's roots (JSFlowGraphRoots, below): its values, its bases and its rings of parked bases,
   each base written with the heap frames stashed on it and a parked one with its park. JS_FlowGraphReadFlow
   rebuilds the values into `vals`, each base into `frames` as a suspended flow the caller owns (JS_FlowResume,
   JS_FlowFree), each ring into `parked` as a detached set the caller owns (JS_PutParkedFlows,
   JS_FreeParkedFlows), all in the order written, and each activation root into `acts`, one counted reference each
   (JS_AsyncDataUnref). A part of a frame the writer has no body for is a DFAIL naming it as the sale census does. */
struct JSFlowGraphRoots;
JS_EXTERN JSFlowGraph *JS_FlowGraphWriteFlow(JSContext *ctx, const struct JSFlowGraphRoots *roots, uint32_t floor);
JS_EXTERN int JS_FlowGraphReadFlow(JSContext *ctx, JSFlowGraph *g, JSValue *vals, JSValue **frames, void **parked,
                                   void **acts);
/* A flow write's bytes taken out for a disk tier and put back before its read: the caller owns them in between,
   allocated with the C library's malloc, and the graph keeps its anchors, cells and holds, which name objects of
   this process, so the bytes are read back only within it. */
JS_EXTERN uint8_t *JS_FlowGraphTakeBytes(JSFlowGraph *g, size_t *len);
JS_EXTERN void JS_FlowGraphPutBytes(JSFlowGraph *g, uint8_t *bytes, size_t len);
/* A written graph's held arrays taken out for a disk tier beside its bytes: its anchors, closed cells, realms, C
   code addresses and their kinds, host objects and their names, and resolving pairs, each as the bytes it is
   (JS_FlowGraphHeldLens, from the graph's counts). Every reference they hold stays counted while they are out, so
   what they name stays live and the bytes are read back only within this process. Take hands the caller each
   array, allocated with the C library's malloc and owned until put back; Put takes arrays of those lengths back,
   NULL for an empty one. A graph whose arrays are out is not read, and is freed by JS_FlowGraphFreeHeldOut, whose
   `read` copies `len` bytes at `off` of the parts laid end to end in JS_FLOW_GRAPH_HELD_* order into `buf`. The
   settle's holds stay with the graph, since a wake asks them of a written stub. */
enum { JS_FLOW_GRAPH_HELD_ANCHORS, JS_FLOW_GRAPH_HELD_CELLS, JS_FLOW_GRAPH_HELD_REALMS, JS_FLOW_GRAPH_HELD_CFNS,
       JS_FLOW_GRAPH_HELD_CFN_KINDS, JS_FLOW_GRAPH_HELD_HOSTS, JS_FLOW_GRAPH_HELD_HOST_NAMES,
       JS_FLOW_GRAPH_HELD_RES, JS_FLOW_GRAPH_HELD_N };
typedef void JSFlowGraphHeldRead(void *opaque, size_t off, void *buf, size_t len);
JS_EXTERN void JS_FlowGraphHeldLens(const JSFlowGraph *g, size_t lens[JS_FLOW_GRAPH_HELD_N]);
JS_EXTERN void JS_FlowGraphTakeHeld(JSFlowGraph *g, void *parts[JS_FLOW_GRAPH_HELD_N]);
JS_EXTERN void JS_FlowGraphPutHeld(JSFlowGraph *g, void *const parts[JS_FLOW_GRAPH_HELD_N]);
JS_EXTERN void JS_FlowGraphFreeHeldOut(JSContext *ctx, JSFlowGraph *g, JSFlowGraphHeldRead *read, void *opaque);
/* The host bytes a graph keeps beside its serialized bytes: its held arrays at each one's capacity while they are
   resident, its holds and the settle's named lists, and the flat strings it anchors that no other holder keeps
   (while its arrays are out, as the take measured them). */
JS_EXTERN size_t JS_FlowGraphHeldBytes(const JSFlowGraph *g);
/* The C library blocks JS_FlowGraphFree gives back, each measured by `block`, which answers a live block's bytes
   and 0 for NULL, added to `acc` by what they hold: the graph itself, its serialized bytes while resident, its
   anchors' array, its holds (the write's and the settle's object, cell and activation lists) and its other arrays
   (cells, realms, C functions, hosts, gaps, resolving pairs). The values and cells those arrays name are the
   runtime's, so a census beside the runtime's own count holds each once. */
typedef struct JSFlowGraphBlocks {
    size_t graph, bytes, anchors, holds, other;
} JSFlowGraphBlocks;
JS_EXTERN void JS_FlowGraphBlocksAdd(const JSFlowGraph *g, size_t (*block)(const void *p), JSFlowGraphBlocks *acc);
/* A flow write's settle, once every holder the flow itself had has given its reference back (a sale's release),
   inside the release scope that owes the cycles it lets go. An object or closed cell the write built by content
   that something outside the write still names, and everything such a one names in turn (by the collector's
   mark edges, and a resolving function's pair), is read back by JS_FlowGraphReadFlow as itself; the write's
   reference on every other is given back. Returns how many it kept. A released write is read only once settled.
   The objects given back are absent (JSGCCycleStats), which a crossing collection counts among its survivors as a run
   that wrote none would hold them live, until the read, inside a residency span, rebuilds them or the graph is
   freed unread. */
JS_EXTERN uint32_t JS_FlowGraphSettle(JSContext *ctx, JSFlowGraph *g);
/* Whether a settled flow write reads `v` back as itself (an object the settle found named outside it). */
JS_EXTERN bool JS_FlowGraphNames(const JSFlowGraph *g, JSValueConst v);
/* The objects a settled flow write reads back as themselves (the set JS_FlowGraphNames asks), borrowed from the
   write, which holds a reference on each until it is freed; returns how many. */
JS_EXTERN uint32_t JS_FlowGraphNamedObjects(const JSFlowGraph *g, const void *const **objs);
/* A flow's roots, each list in the caller's order: its values, its bases (JS_FlowNew's and JS_FlowNewCall's
   handles), its rings of parked bases (JS_TakeParkedFlows' handles, none NULL), and the async activations it
   names outside its values (the clone JSTimeTravelHooks.async_fork installs for a flow), each written by
   its index among the activations its bases' resume frames stand on, and closed cells written after the values
   (opaque as JS_VarRefRef's). All borrowed. */
typedef struct JSFlowGraphRoots {
    const JSValueConst *vals;
    JSValue *const *frames;
    void *const *parked;
    void *const *acts;
    void *const *cells;
    int n_vals, n_frames, n_parked, n_acts, n_cells;
    /* The roots' holders give their references back before the read (a sale): JS_FlowGraphWriteFlow holds what
       it builds until JS_FlowGraphSettle, and the read needs the settle. Unset, the read is a clone beside a
       live original. */
    bool released;
    /* A survey of the cross-session form, over values only: an anchor or part named only within this process
       (a sibling's shared object, a body of no recorded program, a symbol no build predefines, a realm or cell
       the baseline seal did not name) is a `processLocal` gap. */
    bool cross_session;
    /* The write's host storage may be refused (a RAM-pressure sale, funded only by the block it gave back): a
       refused growth abandons the write, which answers NULL and leaves the heap as it found it. Unset, a refusal
       is the physical floor and stops the process. */
    bool refusable;
} JSFlowGraphRoots;
/* The same walk where a case has no writer yet is recorded rather than stopped on: a class, a value tag, a symbol
   key, a property kind, a weak key or target, an open cell, and every part of a frame (a base by its kind and its
   park site, a heap frame by its shape, a continuation record by its kind, a step machine by its algorithm and by
   the kinds of field it declares). A frame's values are surveyed as roots. Its graph is a census of the writer's
   gaps and of the bytes and anchors written around them; JS_FlowGraphRead refuses it. */
JS_EXTERN JSFlowGraph *JS_FlowGraphSurvey(JSContext *ctx, const JSFlowGraphRoots *roots, uint32_t floor);
JS_EXTERN uint32_t JS_FlowGraphObjects(const JSFlowGraph *g);
/* How many gaps a survey recorded, and gap `i` of them when there is one: its name, a line holding no double
   quote, backslash or control byte and cut to `cap` on a character, and how many times it was met. */
JS_EXTERN uint32_t JS_FlowGraphGap(JSContext *ctx, const JSFlowGraph *g, uint32_t i, char *name, size_t cap,
                                   uint32_t *n);
/* A survey's frames: the bases it was handed, the heap frames stashed on them, the longest one base's chain of
   heap frames, the continuation records and step machines waiting on those frames, and of those parts the heap
   frames and the buffers other chains share, which a write names by reference. */
typedef struct { uint32_t bases, heap, depth, links, shared, shared_bufs; } JSFlowGraphFrames;
JS_EXTERN void JS_FlowGraphFrameCensus(const JSFlowGraph *g, JSFlowGraphFrames *out);
/* A value graph in the cross-session form: JS_FlowGraphWrite's bytes with its anchors, cells and realms named so
   a later process of the same build reads it against its own seal. A thing the seal holds is named by
   JS_BaselineName, a symbol by its predefined atom, and an object born after the seal, at any generation, by
   `born_name` (nonzero when the caller has written it already; such an object is an anchor even above the
   floor). A `defines_shared` write builds an unnamed object the seal does not hold by content even at or below
   the floor. Every object a
   write builds by content is handed to `built` in written order, and the read hands the rebuilt ones to it in the
   same order, so a caller can name them. `defines_shared` marks a write of objects siblings share: a closed cell
   the seal does not hold is shared too: such a write builds it by content and hands it to `cell_built` in written
   order, as the read does its rebuilt ones. `born_cell_name` names one so built (0 for none); any write meeting a
   named one anchors it, which the read resolves by `born_cell` (a new reference, NULL for none), and any other
   write meeting an unnamed shared cell records a gap. A body born after the seal is
   named by its program and its locator (JS_OrphanHash's): `script_name` answers the caller's name for compiled
   program `script` (JS_CompiledScriptGet's index), 0 for none, which leaves the body a gap; the read asks
   `body_value` for the body at a locator of the program so named (a new reference, JS_UNDEFINED for none). */
#define JS_FLOW_GRAPH_HOST_UNNAMED UINT32_MAX
typedef struct JSFlowGraphCross {
    uint32_t (*born_name)(JSValueConst v, void *opaque);
    JSValue (*born_value)(uint32_t name, void *opaque);   /* the read's: a new reference, JS_UNDEFINED for none */
    void (*built)(JSValueConst obj, void *opaque);
    void *opaque;
    bool defines_shared;
    uint32_t (*script_name)(uint32_t script, void *opaque);
    JSValue (*body_value)(uint32_t name, uint64_t locator, void *opaque);
    /* A host's object for a thing of its own (a DOM wrapper) is named by the thing: `host_name` answers 0 for no
       such object and JS_FLOW_GRAPH_HOST_UNNAMED, a gap, for a thing with no name. Its prototype and properties
       are built onto what `host_object` answers for the class and name (a new reference; JS_UNDEFINED refuses). */
    uint32_t (*host_name)(JSValueConst v, void *opaque);
    JSValue (*host_object)(JSContext *ctx, JSClassID class_id, uint32_t name, void *opaque);
    /* A closure's timeline stamp crosses as the caller's name for it, since a handle names a timeline of the
       writing session alone: 0 (the baseline) and JS_TIMELINE_UNPLACED cross as themselves, and the write asks
       `timeline_name` for any other stamp (a name neither of those two), the read `timeline_handle` for the stamp
       a name rebuilds as (a handle of this session, or JS_TIMELINE_UNPLACED). */
    uint32_t (*timeline_name)(uint32_t handle, void *opaque);
    uint32_t (*timeline_handle)(uint32_t name, void *opaque);
    /* A closed cell, opaque here as JS_VarRefRef's: the born names of the shared cells a write builds. */
    uint32_t (*born_cell_name)(const void *cell, void *opaque);
    void *(*born_cell)(uint32_t name, void *opaque);
    void (*cell_built)(void *cell, void *opaque);
} JSFlowGraphCross;
/* The programs JS_FlowCompileStep compiled in a realm the baseline seal names, each (realm, flags, name, source)
   once, in compile order: what another process of this build parses again, evaluating nothing, to hold the same
   bodies. A view is valid until the runtime is freed; `realm` is the realm's baseline name. */
typedef struct { uint32_t realm; int flags; const char *name, *src; size_t len; } JSCompiledScriptView;
JS_EXTERN uint32_t JS_CompiledScriptCount(JSRuntime *rt);
JS_EXTERN void JS_CompiledScriptGet(JSRuntime *rt, uint32_t i, JSCompiledScriptView *out);
/* The realm the seal named `name`, NULL when it names none (or it died). */
JS_EXTERN JSContext *JS_BaselineRealm(JSRuntime *rt, uint32_t name);
/* The seal's name for `realm`, 0 when it named none (born after the seal): JS_BaselineRealm's inverse. */
JS_EXTERN uint32_t JS_BaselineRealmName(JSContext *realm);
/* A compiled program's entry plus one (0 for a program of no recorded compile), and the body of its nest at
   `locator` (a new reference, JS_UNDEFINED for none). */
JS_EXTERN uint32_t JS_ProgramScript(JSValueConst program);
JS_EXTERN JSValue JS_ProgramBody(JSContext *ctx, JSValueConst program, uint64_t locator);
/* The survey of a cross-session write: its gaps (JS_FlowGraphGap), each a part no name reaches. */
JS_EXTERN JSFlowGraph *JS_FlowGraphCrossSurvey(JSContext *ctx, const JSValueConst *roots, int n, uint32_t floor,
                                               const JSFlowGraphCross *x);
/* The write, for roots whose survey found no gap (asserted): the bytes, the caller's to free with free(). */
JS_EXTERN uint8_t *JS_FlowGraphCrossWrite(JSContext *ctx, const JSValueConst *roots, int n, uint32_t floor,
                                          const JSFlowGraphCross *x, size_t *len);
/* The read into `roots` (n of them, as written). The bytes are input: -1 when a name has no thing of its kind in
   this runtime's seal or the root count differs, with nothing rebuilt; 0 otherwise. */
JS_EXTERN int JS_FlowGraphCrossRead(JSContext *ctx, const uint8_t *bytes, size_t len, const JSFlowGraphCross *x,
                                    JSValue *roots, int n);
/* The same three with closed cells as roots after the values (`cells`, n_cells of them, opaque as
   JS_VarRefRef's): a read puts one counted reference in each of `cells`, and refuses a cell count that differs. */
JS_EXTERN JSFlowGraph *JS_FlowGraphCrossSurveyCells(JSContext *ctx, const JSValueConst *roots, int n,
                                                    void *const *cells, int n_cells, uint32_t floor,
                                                    const JSFlowGraphCross *x);
JS_EXTERN uint8_t *JS_FlowGraphCrossWriteCells(JSContext *ctx, const JSValueConst *roots, int n, void *const *cells,
                                               int n_cells, uint32_t floor, const JSFlowGraphCross *x, size_t *len);
JS_EXTERN int JS_FlowGraphCrossReadCells(JSContext *ctx, const uint8_t *bytes, size_t len, const JSFlowGraphCross *x,
                                         JSValue *roots, int n, void **cells, int n_cells);
/* The closed cells a graph names as anchors (a survey's: every cell at or below its floor), borrowed, and a cell's
   baseline name, 0 for one the seal does not hold. */
JS_EXTERN uint32_t JS_FlowGraphCells(const JSFlowGraph *g, void *const **cells);
JS_EXTERN uint32_t JS_BaselineCellName(JSRuntime *rt, const void *cell);
/* Why a SUSPENDED flow (or the runtime's parked set) cannot be forked at this instant, or NULL: the first step
   machine on its chain whose JSTrampStepDef.unforkable answers. A fork that may wait asks this before cloning
   and waits for the operation to end; a clone of a flow that answers non-NULL aborts. */
JS_EXTERN const char *JS_FlowUnforkable(JSContext *ctx, JSValue *flow);
JS_EXTERN const char *JS_ParkedFlowsUnforkable(JSContext *ctx);
/* The same for a parked set held off the runtime (a JS_TakeParkedFlows handle, left untouched; NULL: none). */
JS_EXTERN const char *JS_ParkedFlowsOfUnforkable(void *parked);
/* The same walk asking JSTrampStepDef.script_forbidden: why the page's code must not run on this flow now. */
JS_EXTERN const char *JS_FlowScriptForbidden(JSContext *ctx, JSValue *flow);
JS_EXTERN const char *JS_ParkedFlowsScriptForbidden(JSContext *ctx);
/* Whether a suspended flow is parked at a microtask checkpoint (JS_STEP_CHECKPOINT): its deepest anchor is a
   machine whose checkpoint request is outstanding. The host runs the flow's microtasks as jobs while it is, and
   resumes it once none is queued. JS_ParkedFlowsAtCheckpoint answers it of the runtime's parked set: the pump's next
   member is the checkpoint's, every other member that does not spin being at it. JS_ResumeParkedFlow resumes a
   member that is not at a checkpoint first, since such a member parked inside the checkpoint. */
JS_EXTERN bool JS_FlowAtCheckpoint(JSValue *flow);
JS_EXTERN bool JS_ParkedFlowsAtCheckpoint(JSRuntime *rt);
/* ECMA-262 §9.6 Agents' Agent Record. JS_NewAgentRecord is HTML §8.1.2.1's create an agent, given canBlock; the
   record is owned by `rt` and freed with it. A realm names its agent once, before it runs code
   (realm.[[AgentSignifier]]), and the surrounding agent of a step is the current realm's. */
typedef struct JSAgentRecord JSAgentRecord;
JS_EXTERN JSAgentRecord *JS_NewAgentRecord(JSRuntime *rt, bool can_block);
JS_EXTERN void JS_SetRealmAgent(JSContext *ctx, JSAgentRecord *agent);
JS_EXTERN JSAgentRecord *JS_GetRealmAgent(JSContext *ctx);
/* The realm after `prev` in `rt`, in creation order (NULL starts the walk, and ends it). A realm being torn
   down is no longer listed. Borrowed. */
JS_EXTERN JSContext *JS_NextRealm(JSRuntime *rt, JSContext *prev);
/* The realm of ECMA-262 §9.4.1 GetActiveScriptOrModule ( )'s answer: the realm of the topmost execution
   context running a script or module's code, or NULL when no such context is on the stack. Borrowed. */
JS_EXTERN JSContext *JS_GetActiveScriptRealm(JSContext *ctx);
/* The realm of HTML §8.1.3.3.1 "Entry"'s entry execution context: the most recent one that running a script or a
   callback pushed, so the first script code under the innermost callback a host member or task invoked. A function
   that script calls, in whatever realm, does not change it. NULL when no such context is on the stack. Borrowed. */
JS_EXTERN JSContext *JS_GetEntryScriptRealm(JSContext *ctx);
JS_EXTERN bool JS_AgentCanBlock(const JSAgentRecord *agent);
/* A host's per-agent values: JS_NewAgentSlot mints a slot every agent of `rt` has, JS_SetAgentSlot stores an
   agent's value once (consumed), JS_GetAgentSlot reads it (borrowed; JS_UNDEFINED before it is set) and
   JS_FreeAgentSlot gives the slot's value back in every agent. Every slot is given back before JS_FreeRuntime. */
JS_EXTERN int JS_NewAgentSlot(JSRuntime *rt);
JS_EXTERN void JS_SetAgentSlot(JSAgentRecord *agent, int slot, JSValue v);
JS_EXTERN JSValueConst JS_GetAgentSlot(const JSAgentRecord *agent, int slot);
JS_EXTERN void JS_FreeAgentSlot(JSRuntime *rt, int slot);
/* The system time zone's offset for Date's local time (ECMAScript §21.4.1.25 LocalTime): minutes of UTC minus
   local time at `time_ms` ms from the epoch, as Date.prototype.getTimezoneOffset answers. Process-wide, and
   required before any script reads local time. */
typedef int JSLocalTimeZoneOffsetFunc(int64_t time_ms);
JS_EXTERN void JS_SetLocalTimeZoneOffsetFunc(JSLocalTimeZoneOffsetFunc *fn);
/* set the [IsHTMLDDA] internal slot */
JS_EXTERN void JS_SetIsHTMLDDA(JSContext *ctx, JSValueConst obj);

typedef struct JSModuleDef JSModuleDef;

/* return the module specifier (allocated with js_malloc()) or NULL if
   exception */
typedef char *JSModuleNormalizeFunc(JSContext *ctx,
                                    const char *module_base_name,
                                    const char *module_name, void *opaque);
typedef char *JSModuleNormalizeFunc2(JSContext *ctx,
                                     const char *module_base_name,
                                     const char *module_name,
                                     JSValueConst attributes,
                                     void *opaque);
typedef JSModuleDef *JSModuleLoaderFunc(JSContext *ctx,
                                        const char *module_name, void *opaque);

/* module loader with import attributes support */
typedef JSModuleDef *JSModuleLoaderFunc2(JSContext *ctx,
                                         const char *module_name, void *opaque,
                                         JSValueConst attributes);

/* return -1 if exception, 0 if OK */
typedef int JSModuleCheckSupportedImportAttributes(JSContext *ctx, void *opaque,
                                                   JSValueConst attributes);

/* module_normalize = NULL is allowed and invokes the default module
   filename normalizer */
JS_EXTERN void JS_SetModuleLoaderFunc(JSRuntime *rt,
                                      JSModuleNormalizeFunc *module_normalize,
                                      JSModuleLoaderFunc *module_loader, void *opaque);

/* same as JS_SetModuleLoaderFunc but with import attributes support */
JS_EXTERN void JS_SetModuleLoaderFunc2(JSRuntime *rt,
                                       JSModuleNormalizeFunc *module_normalize,
                                       JSModuleLoaderFunc2 *module_loader,
                                       JSModuleCheckSupportedImportAttributes *module_check_attrs,
                                       void *opaque);

/* HostLoadImportedModule (16.2.1.10) is permitted to complete ASYNCHRONOUSLY, and a browser's always does — a
   module's source comes off the network. A loader that has the bytes returns the JSModuleDef as before; one
   that must fetch them calls this with a promise that settles with the module's SOURCE TEXT and then returns
   NULL WITHOUT throwing. The load finishes on that promise's reaction: the source is compiled under the
   specifier (so a second import of it finds the record loaded), linked, evaluated, and the import's promise
   settles with the namespace. The importing flow stays suspended on its own `await` throughout — the scope that
   ran the import is never re-run, which would be a replay. */
JS_EXTERN void JS_ModuleLoadPending(JSContext *ctx, JSValue source_promise);

/* Set an attributes-aware module normalizer. Call after JS_SetModuleLoaderFunc2. */
JS_EXTERN void JS_SetModuleNormalizeFunc2(JSRuntime *rt,
                                          JSModuleNormalizeFunc2 *module_normalize);

/* ECMAScript §13.3.12.1.1 HostGetImportMetaProperties ( moduleRecord ), with §13.3.12.1 step 4.c folded in:
   defines the host's properties on `meta`, module `m`'s fresh null-prototype import.meta object. Called once
   per module per timeline, when its `import.meta` is first evaluated. Returns 0, or -1 with a throw live (an
   allocation failure; the spec's CreateDataPropertyOrThrow is `!`). NULL leaves the object empty. */
typedef int JSModuleImportMetaFunc(JSContext *ctx, JSModuleDef *m, JSValueConst meta);
JS_EXTERN void JS_SetModuleImportMetaFunc(JSRuntime *rt, JSModuleImportMetaFunc *func);
/* ECMAScript §13.3.10.2 EvaluateImportCall's specifier at the import() call, at the call's own frame: unknown
   external input before the operator answers an unknown namespace, or step 8's specifierString before step 12
   queues HostLoadImportedModule. `referrer` is the importing script's name (step 1's referrer, NULL for none),
   both borrowed for the call. NULL is no host listening. */
typedef void JSModuleImportCallFunc(JSContext *ctx, const char *referrer, JSValueConst specifier);
JS_EXTERN void JS_SetModuleImportCallFunc(JSRuntime *rt, JSModuleImportCallFunc *func);
/* The embedder's run of record `m` (JS_EvalFunction of a module record) has returned from ECMAScript §16.2.1.6.1.3
   Evaluate ( ): the graph's bodies have run up to each one's first `await`. Called once per evaluation, from the
   job that evaluates, so never at a park inside a body, never for a load or link that failed first, and never for
   a dynamic import(). `m` is borrowed for the call. NULL is no host listening. */
typedef void JSModuleEvaluatedFunc(JSContext *ctx, JSModuleDef *m);
JS_EXTERN void JS_SetModuleEvaluatedFunc(JSRuntime *rt, JSModuleEvaluatedFunc *func);

/* return the import.meta object of a module */
JS_EXTERN JSValue JS_GetImportMeta(JSContext *ctx, JSModuleDef *m);
JS_EXTERN JSAtom JS_GetModuleName(JSContext *ctx, JSModuleDef *m);
JS_EXTERN JSValue JS_GetModuleNamespace(JSContext *ctx, JSModuleDef *m);

/* associate a JSValue to a C module */
JS_EXTERN int JS_SetModulePrivateValue(JSContext *ctx, JSModuleDef *m, JSValue val);
JS_EXTERN JSValue JS_GetModulePrivateValue(JSContext *ctx, JSModuleDef *m);

/* JS Job support */

typedef JSValue JSJobFunc(JSContext *ctx, int argc, JSValueConst *argv);
/* The site a queued job's run enters, by JS_RunningSiteHash's rule: the entry (opcode 0) of the body its callee names (a
   promise reaction's handler, a host call's callee, a thenable's `then`; a bound callee's target), or for an async
   activation's continuation the site that activation is suspended at. Answers 0 for a job whose callee has no
   bytecode body, and for a job kind this runtime does not queue with a callee. */
JS_EXTERN int JS_JobSiteHash(JSContext *ctx, JSJobFunc *job, int argc, JSValueConst *argv, uint64_t *out);
JS_EXTERN int JS_EnqueueJob(JSContext *ctx, JSJobFunc *job_func,
                            int argc, JSValueConst *argv);
/* …onto a TASK SOURCE instead of the microtask queue. See JS_EnqueueCallTask, whose `source` this takes for
   the same reason and under the same contract. */
JS_EXTERN int JS_EnqueueTaskJob(JSContext *ctx, JSJobFunc *job_func,
                                int argc, JSValueConst *argv, JSTaskSource source);

/* forced-exec ASYNC-AS-FLOW: every enqueued job (a promise .then/.catch/.finally reaction, queueMicrotask, a
   thenable-resolve, a dynamic-import continuation) is routed to the SCHEDULER as a first-class flow instead of a
   global drain loop. This hook is called at JS_EnqueueJob time; it returns 1 if the host took OWNERSHIP of the
   job (the fork then does NOT add it to the global job list), or 0 to fall back to the default global enqueue.
   The host dups argv and later invokes job_func(ctx, argc, argv) under the enqueuing flow's per-flow COW — so a
   reaction runs in its flow's timeline (correct microtask ordering) and is isolated from other flows' reactions.
   job_func is an opaque JSJobFunc pointer the host calls back through; it never needs the quickjs-internal symbol.
   `is_task` says WHICH of HTML 8.1.7's two queues this belongs to — false for a microtask, true for a task
   source. A host that takes ownership takes the ordering rule with it: it may not begin a task while any
   microtask it holds is still outstanding. It is a parameter rather than a second hook because a host that
   registers one and forgets the other silently loses every job of the kind it forgot.
   `handle` IS THE JOB'S IDENTITY and the host must record it beside the job, because the host is then the only
   thing that can find it again: the removal hook below names a job by this and by nothing else. It is allocated
   HERE rather than by the host so that one runtime issues every handle — a host-side counter would collide with
   the runtime's own queues the moment a callback is queued with no flow to own it. It is carried across the
   baseline handover too, so a task the user agent queued before the frontier existed keeps the name its tracker
   already holds.
   `source` IS §8.1.7.1's TASK SOURCE and travels for the same reason `is_task` does: the host owns the queues,
   so the host is the only thing that can answer whether one source has landed in two of them, and it cannot
   answer that from a value it was never handed. JS_TASK_SOURCE_UNSTATED whenever `is_task` is false — a microtask has no
   source — which makes the pair a two-sided statement the host can assert rather than a field it must trust. */
typedef int (*JSJobEnqueueHook)(JSContext *ctx, JSJobFunc *job_func, int argc, JSValueConst *argv,
                                bool is_task, JSTaskSource source, JSTaskHandle handle);
JS_EXTERN void JS_SetJobEnqueueHook(JSJobEnqueueHook h);

/* THE OTHER HALF OF OWNERSHIP. A host that TOOK a job is the only thing that can give it back, so the drop
   below asks it — HTML §7.5.10 step 5 removes every task whose document is a destroyed Document "without
   running those tasks", and a task that ran anyway would script a document whose browsing context is null.
   The hook answers how many it dropped, and is asked for a REALM because that is what a queued job records:
   the enqueue hook is handed `ctx` and a document is one realm. A host that registers the enqueue hook and
   not this one silently keeps every task of every destroyed document, which is the same failure as
   registering one queue's hook and forgetting the other's. */
typedef int (*JSJobDropHook)(JSContext *ctx);
JS_EXTERN void JS_SetJobDropHook(JSJobDropHook h);

/* HTML §7.5.10 step 5 — remove every queued job belonging to `ctx` WITHOUT running it, from the runtime's own
   two queues and from whatever the enqueue hook's owner is holding. Answers the number removed, so a caller
   can assert that a second call finds none. */
JS_EXTERN int JS_DropJobsForContext(JSContext *ctx);

/* The callbacks the baseline queued before any flow existed. JS_AdoptBaselineCalls moves every one still waiting
   onto the adopted list and answers how many; a host that owns the queues calls it when it opens its session,
   before it mints a timeline, and nothing is handed to the enqueue hook. JS_BaselineCallsEach hands each adopted
   one to `visit` in arrival order with the fields the enqueue hook would be given and answers how many: the host
   gives a copy to every timeline it mints from the baseline, which holds the same pre-boot state. The arguments
   are borrowed. JS_ReleaseBaselineCalls gives the list back; it must run while every entry's realm is alive. */
typedef void (*JSBaselineCallVisit)(void *ud, JSContext *ctx, JSJobFunc *job_func, int argc, JSValueConst *argv,
                                    bool is_task, JSTaskSource source, JSTaskHandle handle);
JS_EXTERN int JS_AdoptBaselineCalls(JSRuntime *rt);
JS_EXTERN int JS_BaselineCallsEach(JSRuntime *rt, JSBaselineCallVisit visit, void *ud);
JS_EXTERN void JS_ReleaseBaselineCalls(JSRuntime *rt);
/* The job JS_EnqueueCallTask queues (argv[0] is the callee, the rest its arguments) and a task handle, for a host
   that hands one call task to each timeline it seeds itself rather than through the enqueue hook. */
JS_EXTERN JSJobFunc *JS_CallTaskJob(void);
JS_EXTERN JSTaskHandle JS_NewTaskHandle(JSRuntime *rt);
/* The last handle this runtime issued, and a raise of its counter to at least `last`. A host that restores work
   another process queued holds that process's handles, in its queued jobs and in the trackers that name them, so
   it raises the counter past them before this runtime issues another; the counter never moves down. */
JS_EXTERN JSTaskHandle JS_LastTaskHandle(JSRuntime *rt);
JS_EXTERN void JS_TaskHandlesPast(JSRuntime *rt, JSTaskHandle last);
/* Every job callee this runtime enqueues, in an order its source fixes, and their count in `*n`: a position in the
   list names a callee for every process of one build. */
JS_EXTERN JSJobFunc *const *JS_JobFuncs(int *n);

/* THE SAME OWNERSHIP SEAM, BY NAME INSTEAD OF BY REALM — the hook a host that TOOK a job answers when ONE job
   is to be taken back off its queue. It never fights JS_DropJobsForContext: that one removes by document and
   this one by identity, so a job the destroy already removed is simply not found here (and the reverse).
   IT IS ASKED OF THE HOST'S RUNNING FLOW ALONE, and that is a statement about the design rather than a
   convenience. A fork COPIES the parent's queued jobs, so after a branch two flows hold two jobs bearing one
   handle — two timelines' copies of the same queued task — and each arm's tracker names its OWN. A hook that
   swept every flow would delete the sibling's task from the sibling's timeline, which is the shared-state bug
   this engine's per-flow queues exist to make impossible. Answers the number removed: 0 or 1. */
typedef int (*JSJobRemoveHook)(JSTaskHandle handle);
JS_EXTERN void JS_SetJobRemoveHook(JSJobRemoveHook h);

/* REMOVE ONE QUEUED CALLBACK BY ITS HANDLE, WITHOUT RUNNING IT — HTML's "remove <task> from its task queue",
   the step every toggle task tracker rests on (§4.11.1 details, §4.11.4 dialog, §6.12 popover).
   ANSWERS 0 OR 1, AND 0 IS ORDINARY. A handle outlives the task it names: the task may already have run, may
   be running RIGHT NOW (a `toggle` listener that closes the dialog again asks for the removal of the very task
   dispatching it — the spec's own no-op, because a running task has already left its queue), or may have gone
   with a destroyed document or a paged-out flow. So this is a lookup that answers honestly, never a use-after-
   free and never an assert. What it DOES assert is that a handle names at most one queued callback anywhere,
   which is the property the monotone allocation is for. */
JS_EXTERN int JS_RemoveQueuedTask(JSRuntime *rt, JSTaskHandle handle);

JS_EXTERN bool JS_IsJobPending(JSRuntime *rt);
JS_EXTERN JSContext *JS_GetPendingJobContext(JSRuntime *rt);
JS_EXTERN int JS_ExecutePendingJob(JSRuntime *rt, JSContext **pctx);


/* HTML §2.7.8's `memory`, seeded with the transfer list — the one fact a serializer cannot derive from the
 * graph it is walking, because it is a fact about the CALL and not about the value.
 *
 * HTML §2.7.8 step 1 puts every entry of transferList into `memory` before StructuredSerializeInternal runs,
 * and HTML §2.7.4's step 2 is "If memory[value] exists, then return memory[value]" — so a transferable REACHED
 * FROM INSIDE the message body serializes as its data holder rather than being cloned or refused. HTML §2.7.9
 * is the mirror: it fills `memory` with the objects its transfer-receiving steps built and only then
 * deserializes, and HTML §2.7.7's step 2 reads that map, so such a reference comes back as THE SAME OBJECT as
 * the corresponding entry of [[TransferredValues]] — not a copy of it.
 * THOSE TWO NUMBERS WERE §2.7.1 AND §2.7.2 AND WERE A RETIRED EDITION'S — `memory` belongs to
 * StructuredSerializeInternal, which is §2.7.4, and §2.7.1 is "Serializable objects". They were invisible while
 * this banner named no standard, and the diff that added HTML anchors here is what moved them into the judged
 * population: writing a standard's name at ONE site re-decides every bare number in the file. That identity is the whole point: it is what makes
 * `port.postMessage({p: other}, [other])` deliver a message whose `p` IS the moved port.
 *
 * THE MAP IS A PARAMETER, NOT A SCOPE. It belongs to ONE serialization: a writer and a reader running in the
 * same turn (a same-agent delivery) each carry their own, and neither can see the other's. A hook installed on
 * the runtime would instead be one map answering for every serialization the agent ever performs.
 *
 * The two halves share one numbering, and it is the transfer list's. §2.7.8 appends one data holder per list
 * entry in list order; §2.7.9 appends one value per data holder in holder order. So the writer answers an index
 * into the transfer list and the reader resolves that same index against [[TransferredValues]]. */
typedef struct JSTransferWriteHook {
    /* The index of `obj` in the transfer list, or -1 when it is not in it. Called for objects only. */
    int (*index_of)(JSContext *ctx, void *opaque, JSValueConst obj);
    void *opaque;
} JSTransferWriteHook;

typedef struct JSTransferReadHook {
    /* [[TransferredValues]][index], owned by the caller. `count` is that list's length, and the reader refuses
       a stream naming an index outside it rather than asking — an index it cannot resolve is a corrupt stream,
       not a value. A stream carrying such a reference is likewise refused outright by a read given no hook:
       the tag is readable only where the host supplied the map that gives it a meaning. */
    JSValue (*value_at)(JSContext *ctx, void *opaque, uint32_t index);
    uint32_t count;
    void *opaque;
} JSTransferReadHook;

/* HTML §2.7.1's SERIALIZABLE OBJECTS — the host's answer for a platform object, which this writer cannot
 * derive and must not guess. HTML §2.7.1 "Serializable objects" makes the property one of an INTERFACE —
 * "Platform objects can be serializable objects if their primary interface is decorated with the
 * [Serializable] IDL extended attribute" — and the writer below knows only CLASSES. Without these two hooks
 * its class dispatch falls through to a refusal, which is HTML §2.7.4 step 20's answer for a platform object
 * that is NOT serializable and a wrong answer for one that is.
 *
 * The wire carries an identifier and then one sub-value. HTML §2.7.4 StructuredSerializeInternal ( value,
 * forStorage [ , memory ] ) step 19 is "Otherwise, if value is a platform object that is a serializable
 * object:", whose sub-steps are "Let typeString be the identifier of the primary interface of value", "Set
 * serialized to { [[Type]]: typeString }" and "Set deep to true"; its step 26's THIRD arm then performs "the
 * serialization steps for value's primary interface". Those steps "may need to perform a sub-serialization",
 * which the same step defines as "an operation which takes as input a value subValue, and returns
 * StructuredSerializeInternal(subValue, forStorage, memory)" — the SAME walk under the SAME `memory`. So the
 * one value `serialize` answers is pushed on this writer's own work stack rather than handed to a nested
 * JS_WriteObject, which would open a second object_list and neither terminate a cycle nor preserve `===`.
 *
 * The reader creates before it fills, and that is HTML §2.7.7's own order rather than a preference. Step 22
 * is "Otherwise:" — "Let interfaceName be serialized.[[Type]]", "If the interface identified by interfaceName
 * is not exposed in targetRealm, then throw a \"DataCloneError\" DOMException", "Set value to a new instance
 * of the interface identified by interfaceName, created in targetRealm", "Set deep to true". Step 23 is "Set
 * memory[serialized] to value". Step 24's last arm performs the deserialization steps. So the instance is in
 * the object-reference list BEFORE any sub-value is read, which is what makes a graph reaching one platform
 * object twice come back as ONE object.
 * BC_TAG_TYPED_ARRAY's reserve-and-patch is the wrong idiom to copy and it is the nearest one: it reserves
 * because a typed array cannot exist before its buffer, and HTML §2.7.1 says of these steps that value "will
 * be a newly-created instance of the platform object type in question, with none of its internal data set up;
 * setting that up is the job of these steps". A serializable CAN exist first, so a row is TWO operations. */
typedef struct JSSerializableWriteHook {
    /* HTML §2.7.4 step 19's "the identifier of the primary interface of value", or NULL when `obj` is not a
       serializable platform object — in which case step 20's refusal stands. Called for objects no JavaScript
       arm of the walk took. */
    const char *(*interface_of)(JSContext *ctx, void *opaque, JSValueConst obj);
    /* HTML §2.7.4 step 26's third arm, as ONE owned value the writer then sub-serializes, or JS_EXCEPTION
       with a throw live. ONE value rather than a Record of fields is this embedding's choice and not the
       standard's count: a host that has several fields to write puts them in a holder the same walk reaches. */
    JSValue (*serialize)(JSContext *ctx, void *opaque, JSValueConst obj);
    void *opaque;
} JSSerializableWriteHook;

typedef struct JSSerializableReadHook {
    /* HTML §2.7.7 step 22's "a new instance of the interface identified by interfaceName, created in
       targetRealm", with none of its internal data set up — or JS_EXCEPTION, which is that step's own
       refusal for an interface the target realm does not expose. */
    JSValue (*create)(JSContext *ctx, void *opaque, const char *name);
    /* HTML §2.7.7 step 24's last arm, given the instance `create` answered and the sub-deserialization of the
       one value the write produced. 0, or -1 with a throw live. */
    int (*deserialize)(JSContext *ctx, void *opaque, JSValueConst value, JSValueConst sub);
    void *opaque;
} JSSerializableReadHook;

/* Object Writer/Reader (currently only used to handle precompiled code) */
#define JS_WRITE_OBJ_BYTECODE  (1 << 0) /* allow function/module */
#define JS_WRITE_OBJ_BSWAP     (0)      /* byte swapped output (obsolete, handled transparently) */
#define JS_WRITE_OBJ_REFERENCE (1 << 3) /* allow object references to encode arbitrary object graph */
#define JS_WRITE_OBJ_STRIP_SOURCE  (1 << 4) /* do not write source code information */
#define JS_WRITE_OBJ_STRIP_DEBUG   (1 << 5) /* do not write debug information */
JS_EXTERN uint8_t *JS_WriteObject(JSContext *ctx, size_t *psize, JSValueConst obj, int flags);
/* ... and with §2.7.8's seeded `memory`. NULL is an unseeded one, which is every write that is not a
   StructuredSerializeWithTransfer. */
JS_EXTERN uint8_t *JS_WriteObject3(JSContext *ctx, size_t *psize, JSValueConst obj,
                                   int flags, const JSTransferWriteHook *transfer);
/* ... and with HTML §2.7.1's serializable seam beside it. NULL is a write with no seam, which refuses every
   platform object exactly as step 20 does. The two maps are separate parameters because they answer two
   questions: one is about the CALL (which objects did the caller name in its transfer list), the other about
   the INTERFACE (which platform objects does the host serialize at all). */
JS_EXTERN uint8_t *JS_WriteObject4(JSContext *ctx, size_t *psize, JSValueConst obj,
                                   int flags,
                                   const JSTransferWriteHook *transfer,
                                   const JSSerializableWriteHook *serializable);

/* WARNING: only enable JS_READ_OBJ_BYTECODE on input from a trusted
   writer. The bytecode format is not designed to resist a hostile
   producer; loading adversarial bytecode can lead to memory corruption. */
#define JS_READ_OBJ_BYTECODE  (1 << 0) /* allow function/module */
#define JS_READ_OBJ_ROM_DATA  (0)      /* avoid duplicating 'buf' data (obsolete, broken by ICs) */
#define JS_READ_OBJ_REFERENCE (1 << 3) /* allow object references */
JS_EXTERN JSValue JS_ReadObject(JSContext *ctx, const uint8_t *buf, size_t buf_len, int flags);
/* ... and with §2.7.9's `memory`, the [[TransferredValues]] its transfer-receiving steps have already built. */
JS_EXTERN JSValue JS_ReadObject3(JSContext *ctx, const uint8_t *buf, size_t buf_len,
                                 int flags, const JSTransferReadHook *transfer);
/* ... and with HTML §2.7.1's serializable seam. A stream naming a serialized platform object is refused
   outright by a read given none: the tag has no meaning a reader may invent. */
JS_EXTERN JSValue JS_ReadObject4(JSContext *ctx, const uint8_t *buf, size_t buf_len,
                                 int flags,
                                 const JSTransferReadHook *transfer,
                                 const JSSerializableReadHook *serializable);
/* Instantiate and evaluate a bytecode function. Only used when reading a script or module with JS_ReadObject().
   FOR A MODULE THIS IS THE WHOLE OF HTML §8.1.4.4 Calling scripts' "run a module script": it LOADS the graph
   (16.2.1.6.1.1 LoadRequestedModules), and only upon that load's fulfilment LINKS and EVALUATES it — so it
   returns a PROMISE that settles as the module's own evaluation promise does, and the embedder must pump jobs
   for it to progress. A JS_ResolveModule stood beside it to load the graph up front; loading cannot be
   synchronous (a host answers 16.2.1.10 whenever the network does) so there was nothing left for it to do that
   this call does not, and a caller that "resolved" first was asserting a phase order it could not enforce. */
JS_EXTERN JSValue JS_EvalFunction(JSContext *ctx, JSValue fun_obj);

/* Where the innermost activation of a script on the running stack stands: a builtin is not one, so a builtin that asks
   is told of its caller. False for none, and then nothing is written. `*name` is the name its script was compiled under
   (the caller frees it), or JS_ATOM_NULL for code made from a string by eval or Function; the position is 1-based. */
JS_EXTERN bool JS_ActiveScriptPosition(JSContext *ctx, JSAtom *name, int *line, int *col);
/* only exported for os.Worker() */
JS_EXTERN JSAtom JS_GetScriptOrModuleName(JSContext *ctx, int n_stack_levels);
/* only exported for os.Worker() */
JS_EXTERN JSValue JS_LoadModule(JSContext *ctx, const char *basename,
                                const char *filename);

/* C function definition */
typedef enum JSCFunctionEnum {  /* XXX: should rename for namespace isolation */
    JS_CFUNC_generic,
    JS_CFUNC_generic_magic,
    JS_CFUNC_constructor,
    JS_CFUNC_constructor_magic,
    JS_CFUNC_constructor_or_func,
    JS_CFUNC_constructor_or_func_magic,
    JS_CFUNC_f_f,
    JS_CFUNC_f_f_f,
    JS_CFUNC_getter,
    JS_CFUNC_setter,
    JS_CFUNC_getter_magic,
    JS_CFUNC_setter_magic,
    JS_CFUNC_iterator_next,
    /* A CONTINUATION-HOLDING builtin: it re-enters JS from a loop whose state lives in C locals, and a C frame
       cannot be parked. So the builtin IS a step machine — there is no JS_Call loop version of it to fall back
       to — and `magic` indexes its row in the step table. */
    JS_CFUNC_step,
    JS_CFUNC_consume,     /* a builtin with NO C BODY whose machine is named by an ITERCONS_* id in magic, so the
                             callee CARRIES which machine it wants and the interpreter asks ONE question instead
                             of a per-builtin identity test. Same shape as JS_CFUNC_step: the function pointer is
                             unused, because there is no C body left to call.
                             Named for what nearly all of them do — CONSUME an iterator in a loop — but the id
                             namespace answers WHICH MACHINE, and several of its members are not walks over an
                             iterator at all: Array.from over an array-like (length + indices, no @@iterator),
                             Iterator.from, the keyed promise combinators (own keys), and Promise.try (a
                             callback). Those are different ALGORITHMS reached through one declaration, never
                             fallbacks for the walk. */
    JS_CFUNC_iterdrive,   /* a lazy Iterator Helper's own .next(): the DRIVE is a coroutine on the tramp
                             (do_iter_helper_step), and there is no C body left to call. It needs a cproto of its
                             own rather than JS_CFUNC_step because its DELIVERY has modes — the same drive
                             finishes into a direct call, a for-of, an OP_iterator_next, or a consuming machine —
                             which a step machine's push-the-result cannot express. The function pointer is
                             unused, as for consume and step. */
    JS_CFUNC_step_ctor,   /* a step machine that is ALSO a constructor (String): `new C(x)` and `C(x)` are two
                             spellings of one builtin, and which one ran is already carried by the receiver slot
                             (new_target for a construct, undefined for a call). Separate from JS_CFUNC_step only
                             so that a step METHOD stays a non-constructor — `new String.prototype.concat()` must
                             throw — and so IsConstructor answers true for the ones that are. */
} JSCFunctionEnum;

typedef union JSCFunctionType {
    JSCFunction *generic;
    JSValue (*generic_magic)(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic);
    JSCFunction *constructor;
    JSValue (*constructor_magic)(JSContext *ctx, JSValueConst new_target, int argc, JSValueConst *argv, int magic);
    JSCFunction *constructor_or_func;
    double (*f_f)(double);
    double (*f_f_f)(double, double);
    JSValue (*getter)(JSContext *ctx, JSValueConst this_val);
    JSValue (*setter)(JSContext *ctx, JSValueConst this_val, JSValueConst val);
    JSValue (*getter_magic)(JSContext *ctx, JSValueConst this_val, int magic);
    JSValue (*setter_magic)(JSContext *ctx, JSValueConst this_val, JSValueConst val, int magic);
    JSValue (*iterator_next)(JSContext *ctx, JSValueConst this_val,
                             int argc, JSValueConst *argv, int *pdone, int magic);
} JSCFunctionType;

JS_EXTERN JSValue JS_NewCFunction2(JSContext *ctx, JSCFunction *func,
                                   const char *name,
                                   int length, JSCFunctionEnum cproto, int magic);
/* Names `v`, a C function of `ctx` or a platform object that host code made outside page code (no definition
   name yet, asserted), by its definition `spelling`, a `%…%` name one object per realm wears (Web IDL §3.7.1
   Interface object's `%URL%`, a Window's `%Window.location%`), as a builtin a function list defines is named:
   JS_IntrinsicName answers it in that realm; the definition replaces a creation name minted during the setup
   of a realm a path made. */
JS_EXTERN void JS_SetDefName(JSContext *ctx, JSValueConst v, const char *spelling);
/* Names builtin `fn` of `ctx`, which host code defines on `home` under the function name `name`, by that definition,
   where JS_IntrinsicName names `home` by its class slot or as the global object; does nothing for another home, for a
   value that is no C function, and for a function already defined elsewhere. */
JS_EXTERN void JS_SetDefHome(JSContext *ctx, JSValueConst fn, JSValueConst home, const char *name);
JS_EXTERN JSValue JS_NewCFunction3(JSContext *ctx, JSCFunction *func,
                                   const char *name,
                                   int length, JSCFunctionEnum cproto, int magic,
                                   JSValueConst proto_val, int n_fields);
JS_EXTERN JSValue JS_NewCFunctionData(JSContext *ctx, JSCFunctionData *func,
                                      int length, int magic, int data_len,
                                      JSValueConst *data);
JS_EXTERN JSValue JS_NewCFunctionData2(JSContext *ctx, JSCFunctionData *func,
                                       const char *name,
                                       int length, int magic, int data_len,
                                       JSValueConst *data);
/* DECLARE THAT AN ATTRIBUTE GETTER'S C BODY RUNS NONE OF THE PAGE'S CODE — the C-function twin of
   JSClassExoticMethods' get_own_property_no_user_code below, made at the point the member is installed.
 *
 * WHAT IT BUYS. A property read that lands on an accessor may not invoke it from C: §10.1.8.1 OrdinaryGet
 * ( obj, propertyKey, receiver ) step 7 is `Return ? Call(getter, receiver)`, the getter is normally the page's
 * function, and a C activation has no flow base under it — a loop in that body would drive to completion
 * instead of parking, so the read opcodes route it onto the trampoline and a C reader that reaches one aborts
 * naming the site. That reasoning is entirely about a body that RUNS THE PAGE. It is vacuous for a C getter
 * that runs none: there is no continuation to hold, nothing to preempt, and the routed path reaches the very
 * same C function through the very same dispatch. A member that says so is answered where it is asked.
 *
 * WHAT IT DOES NOT BUY, AND THIS IS THE HALF THAT MATTERS. The default is UNDECLARED and stays undeclared:
 * saying nothing means "this needs routing, and it crashes". The declaration is not a way to quiet an abort —
 * it is a CLAIM, and a false one FIRES: while a declared getter runs, entry into any bytecode body aborts and
 * names this member, because bytecode is the one door the page's code comes through. A getter that later gains
 * a route to the page — a [[Get]] on an object whose prototype the page can extend, a coercion of a value the
 * page can make an object, a callback — therefore crashes rather than silently keeping an exemption it has
 * stopped deserving. Declare a member only where you would be content for the engine to prove you wrong.
 *
 * It takes the minted FUNCTION OBJECT, so the claim is per member and never per installer, per file or per
 * function pointer: two members sharing one C body with different magics are two objects and two decisions. */
JS_EXTERN void JS_DeclareCFunctionNoUserCode(JSValueConst func_obj);

typedef void JSCClosureFinalizerFunc(void*);
JS_EXTERN JSValue JS_NewCClosure(JSContext *ctx, JSCClosure *func,
                                 const char *name,
                                 JSCClosureFinalizerFunc *opaque_finalize,
                                 int length, int magic, void *opaque);

static inline JSValue JS_NewCFunction(JSContext *ctx, JSCFunction *func,
                                      const char *name, int length)
{
    return JS_NewCFunction2(ctx, func, name, length, JS_CFUNC_generic, 0);
}

static inline JSValue JS_NewCFunctionMagic(JSContext *ctx, JSCFunctionMagic *func,
                                           const char *name, int length,
                                           JSCFunctionEnum cproto, int magic)
{
    /* Used to squelch a -Wcast-function-type warning. */
    JSCFunctionType ft;
    ft.generic_magic = func;
    return JS_NewCFunction2(ctx, ft.generic, name, length, cproto, magic);
}
JS_EXTERN int JS_SetConstructor(JSContext *ctx, JSValueConst func_obj,
                                JSValueConst proto);

/* C property definition */

typedef struct JSCFunctionListEntry {
    const char *name;       /* pure ASCII or UTF-8 encoded */
    uint8_t prop_flags;
    uint8_t def_type;
    int16_t magic;
    union {
        struct {
            uint8_t length; /* XXX: should move outside union */
            uint8_t cproto; /* XXX: should move outside union */
            JSCFunctionType cfunc;
        } func;
        struct {
            JSCFunctionType get;
            JSCFunctionType set;
        } getset;
        struct {
            int16_t get_id;     /* step-definition id of the getter */
            int16_t set_id;     /* step-definition id of the setter, or -1 for a getter-only accessor */
        } getset_step;
        struct {
            const char *name;
            int base;
        } alias;
        struct {
            const struct JSCFunctionListEntry *tab;
            int len;
        } prop_list;
        const char *str;    /* pure ASCII or UTF-8 encoded */
        int32_t i32;
        int64_t i64;
        uint64_t u64;
        double f64;
    } u;
} JSCFunctionListEntry;

#define JS_DEF_CFUNC          0
#define JS_DEF_CGETSET        1
#define JS_DEF_CGETSET_MAGIC  2
#define JS_DEF_PROP_STRING    3
#define JS_DEF_PROP_INT32     4
#define JS_DEF_PROP_INT64     5
#define JS_DEF_PROP_DOUBLE    6
#define JS_DEF_PROP_UNDEFINED 7
#define JS_DEF_OBJECT         8
#define JS_DEF_ALIAS          9
#define JS_DEF_PROP_SYMBOL   10
#define JS_DEF_PROP_BOOL     11
#define JS_DEF_CGETSET_STEP  12
#define JS_DEF_CGETSET_STEP_BOTH 13

/* Note: c++ does not like nested designators */
#define JS_CFUNC_DEF(name, length, func1) { name, JS_PROP_WRITABLE | JS_PROP_CONFIGURABLE, JS_DEF_CFUNC, 0, { .func = { length, JS_CFUNC_generic, { .generic = func1 } } } }
#define JS_CFUNC_DEF2(name, length, func1, prop_flags) { name, prop_flags, JS_DEF_CFUNC, 0, { .func = { length, JS_CFUNC_generic, { .generic = func1 } } } }
/* `stepid` is a NAMED STEPDEF_* constant, so the registration line says which machine runs — the same readability
   as JS_CFUNC_MAGIC_DEF naming its C function — and a designated-initializer table makes inserting a row
   incapable of silently repointing an existing one. The step def is NOT stored in JSCFunctionType: that union
   holds function pointers, and putting a data pointer in it is a strict-aliasing violation that survives -O0 and
   segfaults at -O1 (measured: -fno-strict-aliasing passed, plain -O1 crashed). */
#define JS_CFUNC_CONSUME_DEF(name, length, sink) { name, JS_PROP_WRITABLE | JS_PROP_CONFIGURABLE, JS_DEF_CFUNC, sink, { .func = { length, JS_CFUNC_consume, { .generic = NULL } } } }
#define JS_CFUNC_ITERDRIVE_DEF(name, length) { name, JS_PROP_WRITABLE | JS_PROP_CONFIGURABLE, JS_DEF_CFUNC, 0, { .func = { length, JS_CFUNC_iterdrive, { .generic = NULL } } } }
#define JS_CFUNC_STEP_DEF(name, length, stepid) { name, JS_PROP_WRITABLE | JS_PROP_CONFIGURABLE, JS_DEF_CFUNC, stepid, { .func = { length, JS_CFUNC_step, { .generic = NULL } } } }
#define JS_CFUNC_STEP_CTOR_DEF(name, length, stepid) { name, JS_PROP_WRITABLE | JS_PROP_CONFIGURABLE, JS_DEF_CFUNC, stepid, { .func = { length, JS_CFUNC_step_ctor, { .generic = NULL } } } }
#define JS_CFUNC_MAGIC_DEF(name, length, func1, magic) { name, JS_PROP_WRITABLE | JS_PROP_CONFIGURABLE, JS_DEF_CFUNC, magic, { .func = { length, JS_CFUNC_generic_magic, { .generic_magic = func1 } } } }
#define JS_CFUNC_SPECIAL_DEF(name, length, cproto, func1) { name, JS_PROP_WRITABLE | JS_PROP_CONFIGURABLE, JS_DEF_CFUNC, 0, { .func = { length, JS_CFUNC_ ## cproto, { .cproto = func1 } } } }
#define JS_ITERATOR_NEXT_DEF(name, length, func1, magic) { name, JS_PROP_WRITABLE | JS_PROP_CONFIGURABLE, JS_DEF_CFUNC, magic, { .func = { length, JS_CFUNC_iterator_next, { .iterator_next = func1 } } } }
#define JS_CGETSET_DEF(name, fgetter, fsetter) { name, JS_PROP_CONFIGURABLE, JS_DEF_CGETSET, 0, { .getset = { .get = { .getter = fgetter }, .set = { .setter = fsetter } } } }
#define JS_CGETSET_DEF2(name, fgetter, fsetter, prop_flags) { name, prop_flags, JS_DEF_CGETSET, 0, { .getset = { .get = { .getter = fgetter }, .set = { .setter = fsetter } } } }
/* An ACCESSOR whose SETTER is a step machine. A setter is as much the page's entry point as a method is — the
   value it is handed is the page's, and what it does with it (a [[GetOwnProperty]], a Set, a define) is the
   page's code the moment the receiver is a Proxy. The getter stays an ordinary C function; `stepid` names the
   machine the setter runs, exactly as JS_CFUNC_STEP_DEF does. */
#define JS_CGETSET_STEP_DEF(name, fgetter, stepid) { name, JS_PROP_CONFIGURABLE, JS_DEF_CGETSET_STEP, stepid, { .getset = { .get = { .getter = fgetter }, .set = { .setter = NULL } } } }
/* BOTH halves of an accessor are step machines. The ids go in a data member of the entry union, never in
   JSCFunctionType — that union holds FUNCTION pointers, and a data pointer in it is the strict-aliasing trap
   this file learned the hard way. A set_id of -1 declares a getter-only accessor. */
#define JS_CGETSET_STEP_BOTH_DEF(name, get_stepid, set_stepid) { name, JS_PROP_CONFIGURABLE, JS_DEF_CGETSET_STEP_BOTH, 0, { .getset_step = { get_stepid, set_stepid } } }
#define JS_CGETSET_MAGIC_DEF(name, fgetter, fsetter, magic) { name, JS_PROP_CONFIGURABLE, JS_DEF_CGETSET_MAGIC, magic, { .getset = { .get = { .getter_magic = fgetter }, .set = { .setter_magic = fsetter } } } }
/* The same with EXPLICIT property attributes, for a WEB IDL interface rather than an ECMAScript builtin. The
   two disagree: §3.7.6 makes an interface's attributes { enumerable: true, configurable: true } where an
   ECMAScript accessor is configurable-only, and the difference is observable — a non-enumerable `name` on
   DOMException.prototype is one Web IDL's own record conversion SKIPS, so the brand check that should have
   thrown never ran. */
#define JS_CGETSET_MAGIC_DEF2(name, fgetter, fsetter, magic, prop_flags) { name, prop_flags, JS_DEF_CGETSET_MAGIC, magic, { .getset = { .get = { .getter_magic = fgetter }, .set = { .setter_magic = fsetter } } } }
#define JS_PROP_STRING_DEF(name, cstr, prop_flags) { name, prop_flags, JS_DEF_PROP_STRING, 0, { .str = cstr } }
#define JS_PROP_INT32_DEF(name, val, prop_flags) { name, prop_flags, JS_DEF_PROP_INT32, 0, { .i32 = val } }
#define JS_PROP_INT64_DEF(name, val, prop_flags) { name, prop_flags, JS_DEF_PROP_INT64, 0, { .i64 = val } }
#define JS_PROP_DOUBLE_DEF(name, val, prop_flags) { name, prop_flags, JS_DEF_PROP_DOUBLE, 0, { .f64 = val } }
#define JS_PROP_U2D_DEF(name, val, prop_flags) { name, prop_flags, JS_DEF_PROP_DOUBLE, 0, { .u64 = val } }
#define JS_PROP_UNDEFINED_DEF(name, prop_flags) { name, prop_flags, JS_DEF_PROP_UNDEFINED, 0, { .i32 = 0 } }
#define JS_PROP_SYMBOL_DEF(name, val, prop_flags) { name, prop_flags, JS_DEF_PROP_SYMBOL, 0, { .i32 = val } }
#define JS_PROP_BOOL_DEF(name, val, prop_flags) { name, prop_flags, JS_DEF_PROP_BOOL, 0, { .i32 = val } }
#define JS_OBJECT_DEF(name, tab, len, prop_flags) { name, prop_flags, JS_DEF_OBJECT, 0, { .prop_list = { tab, len } } }
#define JS_ALIAS_DEF(name, from) { name, JS_PROP_WRITABLE | JS_PROP_CONFIGURABLE, JS_DEF_ALIAS, 0, { .alias = { from, -1 } } }
#define JS_ALIAS_BASE_DEF(name, from, base) { name, JS_PROP_WRITABLE | JS_PROP_CONFIGURABLE, JS_DEF_ALIAS, 0, { .alias = { from, base } } }

JS_EXTERN int JS_SetPropertyFunctionList(JSContext *ctx, JSValueConst obj,
                                          const JSCFunctionListEntry *tab,
                                          int len);

/* C module definition */

typedef int JSModuleInitFunc(JSContext *ctx, JSModuleDef *m);

JS_EXTERN JSModuleDef *JS_NewCModule(JSContext *ctx, const char *name_str,
                                     JSModuleInitFunc *func);
/* can only be called before the module is instantiated */
JS_EXTERN int JS_AddModuleExport(JSContext *ctx, JSModuleDef *m, const char *name_str);
JS_EXTERN int JS_AddModuleExportList(JSContext *ctx, JSModuleDef *m,
                                      const JSCFunctionListEntry *tab, int len);
/* can only be called after the module is instantiated */
JS_EXTERN int JS_SetModuleExport(JSContext *ctx, JSModuleDef *m, const char *export_name,
                                 JSValue val);
JS_EXTERN int JS_SetModuleExportList(JSContext *ctx, JSModuleDef *m,
                                     const JSCFunctionListEntry *tab, int len);

/* Version */

#define QJS_VERSION_MAJOR 0
#define QJS_VERSION_MINOR 15
#define QJS_VERSION_PATCH 1
#define QJS_VERSION_SUFFIX ""

JS_EXTERN const char* JS_GetVersion(void);

/* Integration point for quickjs-libc.c, not for public use. */
JS_EXTERN uintptr_t js_std_cmd(int cmd, ...);

#ifdef __cplusplus
} /* extern "C" { */
#endif

#endif /* QUICKJS_H */
