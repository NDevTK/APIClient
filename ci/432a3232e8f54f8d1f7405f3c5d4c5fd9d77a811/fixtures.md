# native fixture documents
revision: 432a3232e8f54f8d1f7405f3c5d4c5fd9d77a811
run: https://github.com/NDevTK/APIClient/actions/runs/51234890168 attempt 1

- plain ABORT(134): 1
- plain FAIL: 3
- plain PASS: 3
- plain TIMEOUT: 1

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | docreferrer | FAIL | 6 | @H document-referrer=0 => FAIL |
| plain | embeddedhints | FAIL | 150 | @H embeddedhints-e1=0 embeddedhints-e2=0 => FAIL |
| plain | flowhints | TIMEOUT | 420 | @H flowhints-f1=0 flowhints-f2=0 flowhints-f3=0 flowhints-place=0 => INCOMPLETE |
| plain | quirkhints | FAIL | 5 | @H quirkhints-quirks=0 => FAIL |
| plain | tablehints | ABORT(134) | 5 | @WHY {"phase":"assert","cond":"v != NULL    cssom_supported_css_property_named(name) == NULL","at":"engine/host/browser/core/css/css_computed_value.c:4652","reason":"a property in CSSOM §2 \"Terminology\"'s supported CSS property set answered NO value at any cascade layer AND no initial value, so §6.6.1's answer for a property that is NOT SET is about to be given for one that IS. `cssom_initial_value` reads an `Initial:` line from FOUR sources — lexbor's registry, the table for properties that registry does not carry, the table that overrides an answer it gives, and the background longhand |

passes, with seconds:
plain:floatbfc(5) plain:fitcontrol(7) plain:personact(5) 
