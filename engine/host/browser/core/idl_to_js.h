/* Web IDL §3.2 JavaScript type mapping, from an IDL value to a JavaScript value, for the types whose
 * conversion creates an object: §3.2.17 Dictionary types. The opposite direction, a page's value converted to an
 * IDL value, is core/idl_args.h. */
#ifndef ENGINE_HOST_BROWSER_CORE_IDL_TO_JS_H
#define ENGINE_HOST_BROWSER_CORE_IDL_TO_JS_H
#include "quickjs.h"
#include "core/idl_args.h"

/* Web IDL §3.2.17 Dictionary types, "An IDL dictionary value V is converted to a JavaScript Object value":
   O = OrdinaryObjectCreate(%Object.prototype%), then each member of `d` that exists in V, by step 3.1.2.3's
   ! CreateDataPropertyOrThrow(O, key, value). A define never consults %Object.prototype%, so a setter or a
   non-writable member a page put there neither runs nor refuses the member.
   `vals` holds one value per member of `d`, in `d`'s order, already converted to JavaScript; JS_UNINITIALIZED
   is a member that does not exist in V. `d` is declared by idl_dict_declare at its component's init, which
   seals §3.2.17's order (inherited dictionaries first, each one's members lexicographic), the enumeration order
   a page observes. Takes every value in `vals`. Asserts a member with a default exists, as the spec's note says
   it always does. Never fails: the spec's `!` leaves only allocation, which is a CHECK. */
JSValue idl_dict_to_js(JSContext *ctx, const IdlDictDecl *d, JSValue *vals);

#endif
