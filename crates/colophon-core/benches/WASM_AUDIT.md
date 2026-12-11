# Wasm hook architecture review

Baseline `b32187f`, Extism 1.30.0. These findings follow from code inspection.
The reproduction cases below are proposed regression tests.

## Registration and enablement

1. **All plugins disabled.** [Discovery](../src/modules/plugin/loader.rs)
   filters only when the set of enabled IDs is nonempty. A fresh installation
   and a database containing only disabled rows therefore take the same path.
   [Installation](../src/modules/plugin/status.rs) uses INSERT OR IGNORE, so a
   disabled row can stay disabled in the UI while its hook runs. Test by
   disabling the last plugin and restarting. Distinguish missing rows from
   disabled rows before selecting active modules.
2. **Repeated activation.** [Toggle](../../colophon-server/src/modules/plugin/handler.rs)
   replays [init_all](../src/modules/plugin/manager.rs) against the startup
   snapshot. [Registration](../src/modules/plugin/hook_registry.rs) appends
   entries. With A and B active, toggle B off and on and count A's executions.
   Also start with only A active and enable B. B may be absent from the
   snapshot. Replace only the selected plugin's hooks atomically and reconcile
   persistent status with initialization failures.

Resolve both cases before introducing a longer-lived cache. Keep discovery
metadata separate from active handlers. Test a failed upgrade, disabling a
plugin during a call and replacing the same ID with changed bytes.

## Execution and isolation

- [Article saves](../src/modules/post/hook_dispatcher.rs) await filters in
  priority order. Background actions run in separate tasks. Benchmark the
  complete handler as well as the direct Extism calls.
- [WasmRuntime](../src/modules/plugin/sandbox.rs) stores file-backed manifests.
  The manager reports compilation before checking the bytecode. Each call
  clones a descriptor under a read lock, releases it and creates a plugin on
  the blocking pool. The existing millisecond timer measures only the guest
  call. It excludes construction, queueing, teardown and host JSON conversion.
- The outer five-second timeout stops waiting for a blocking task. It cannot
  forcibly cancel running native compilation. Retain the engine timeout,
  empty host/path allowlists and 160-page memory limit. The 1 MiB output
  check runs after allocation of the returned string.
- If caching compiled code, read bytes asynchronously and compile off the
  async executor without holding registry locks. Key by plugin identity,
  bytecode digest and sandbox settings. Publish only a validated generation.
  Retire old entries on disable or replacement while in-flight calls retain
  their own references. Bound retained memory and recheck Linux idle RSS.
- A reusable instance needs evidence that state cannot leak between requests.
  Test mutable guest globals and host variables across distinct inputs, traps,
  timeouts and concurrent calls. A successful stateless filter alone cannot
  establish isolation.
