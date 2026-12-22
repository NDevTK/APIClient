# web-platform-tests
revision: 4efa54df8dd79a23cdc6fee4039824161fac9beb
corpus: bf4714d
run: https://github.com/NDevTK/APIClient/actions/runs/50985129344 attempt 1

| area | runs | pass | fail | notrun | aborted | errored | s |
|---|---|---|---|---|---|---|---|
| storage | 27 | 59 | 98 | 6 | 0 | 0 | 70 |
| fs | 42 | 140 | 116 | 19 | 5 | 0 | 185 |
| WebCryptoAPI | 157 | 9432 | 29407 | 0 | 3 | 0 | 398 |
| web-locks | 40 | 115 | 52 | 29 | 2 | 0 | 755 |

What aborted the most runs:
```
     1 [engine/host/browser/core/frame/window_proxy.c:707] a navigable rooted under a peer's parent was walked in a timeline that has not taken it — the take (navigable_root_take) resolves the parent in each timeline be
```
