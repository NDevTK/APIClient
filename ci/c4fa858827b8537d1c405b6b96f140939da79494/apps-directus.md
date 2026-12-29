# directus at c4fa858827b8537d1c405b6b96f140939da79494

```
    = note: required for `u32` to implement `TryFrom<&usize>`

Some errors have detailed explanations: E0277, E0308.
For more information about an error, try `rustc --explain E0277`.
error: could not compile `apiclient-renderer-process` (lib) due to 11 previous errors
warning: build failed, waiting for other jobs to finish...
warning: `renderer-solver` (lib) generated 1 warning
file:///home/runner/work/APIClient/APIClient/tools/host_build.mjs:79
  if (c.error || c.status !== 0) throw new Error(`[host-build] cargo build ended ${c.error?.message ?? c.status}`);
                                       ^

Error: [host-build] cargo build ended 101
    at build (file:///home/runner/work/APIClient/APIClient/tools/host_build.mjs:79:40)
    at buildPrograms (file:///home/runner/work/APIClient/APIClient/tools/host_build.mjs:98:31)
    at file:///home/runner/work/APIClient/APIClient/tools/host_build.mjs:116:93
    at ModuleJob.run (node:internal/modules/esm/module_job:343:25)
    at async onImport.tracePromise.__proto__ (node:internal/modules/esm/loader:681:26)
    at async asyncRunEntryPointWithESMLoader (node:internal/modules/run_main:117:5)

Node.js v22.23.5
LIMIT 6000M
Running as unit: run-redebb153759f4c348f298cb1542678ac.scope; invocation ID: c2a09d878f394543aa1d9cab48e8846c
RUN 0
node:events:497
      throw er; // Unhandled 'error' event
      ^

Error: spawn /home/runner/work/APIClient/APIClient/out/apiclient-host ENOENT
    at ChildProcess._handle.onexit (node:internal/child_process:285:19)
    at onErrorNT (node:internal/child_process:483:16)
    at process.processTicksAndRejections (node:internal/process/task_queues:89:21)
Emitted 'error' event on ChildProcess instance at:
    at ChildProcess._handle.onexit (node:internal/child_process:291:12)
    at onErrorNT (node:internal/child_process:483:16)
    at process.processTicksAndRejections (node:internal/process/task_queues:89:21) {
  errno: -2,
  code: 'ENOENT',
  syscall: 'spawn /home/runner/work/APIClient/APIClient/out/apiclient-host',
  path: '/home/runner/work/APIClient/APIClient/out/apiclient-host',
  spawnargs: [
    '--user-data-dir',
    '/tmp/two-RZNMH1/profile',
    '--scripted-window',
    '-',
    '--window-size=1400,800',
    '--seed',
    'http://127.0.0.1:36171/admin/'
  ]
}

Node.js v22.23.5
rc 1
```
```
