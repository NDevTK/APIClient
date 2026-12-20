/* A component self-test's registration. A self-test lives in its component's `<component>_unittest.c`, beside the
   component (engine/build.mjs links those into the smoke program only), and registers itself with TF_SELFTEST or a
   sibling below; test_forced.c's main runs each by name, in the order and with the arguments it states. A
   self-test aborts on the first expectation it finds false. Adding one recompiles its own file and main's. */
#ifndef ENGINE_HOST_TEST_FORCED_SELFTEST_H
#define ENGINE_HOST_TEST_FORCED_SELFTEST_H

typedef struct JSContext JSContext;

/* A registered self-test: its function's name and the function, by the arguments main hands it. */
typedef struct TfSelftest {
    const char *name;
    void (*run)(void);               /* TF_SELFTEST */
    void (*run_ctx)(JSContext *ctx); /* TF_SELFTEST_CTX: the fixture's realm */
    void (*run_str)(const char *s);  /* TF_SELFTEST_STR: a string main states, such as an origin */
} TfSelftest;

/* Enters `t` into the table main runs from, refusing a second registration of its name. Called before main, by
   the constructor TF_SELFTEST defines. */
void tf_selftest_register(const TfSelftest *t);

/* Registers `fn`, a `static void fn(void)` defined above it, under its own name. */
#define TF_SELFTEST(fn)                                                                                   \
    static const TfSelftest tf_selftest_##fn = { .name = #fn, .run = fn };                               \
    __attribute__((constructor)) static void tf_selftest_register_##fn(void) { tf_selftest_register(&tf_selftest_##fn); }
/* Registers `fn`, a `static void fn(JSContext *ctx)` defined above it, under its own name. */
#define TF_SELFTEST_CTX(fn)                                                                               \
    static const TfSelftest tf_selftest_##fn = { .name = #fn, .run_ctx = fn };                           \
    __attribute__((constructor)) static void tf_selftest_register_##fn(void) { tf_selftest_register(&tf_selftest_##fn); }

/* Registers `fn`, a `static void fn(const char *s)` defined above it, under its own name. */
#define TF_SELFTEST_STR(fn)                                                                               \
    static const TfSelftest tf_selftest_##fn = { .name = #fn, .run_str = fn };                           \
    __attribute__((constructor)) static void tf_selftest_register_##fn(void) { tf_selftest_register(&tf_selftest_##fn); }

#endif /* ENGINE_HOST_TEST_FORCED_SELFTEST_H */
