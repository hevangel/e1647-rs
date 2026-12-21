# Experimental browser sandbox

The standalone default-feature WASM library exposes the existing declared
language subset through a versioned API. This does not extend the language
or claim IEEE conformance. The demo runs locally; it is not a hosted service.

Build with the Rust `wasm32-unknown-unknown` target installed:

```sh
node scripts/build_browser.mjs
python3 -m http.server 8000 --directory browser --bind 127.0.0.1
```

Open `http://127.0.0.1:8000`. Use `py` instead of `python3` on Windows.
The generated `browser/e1647.wasm` is ignored by Git. Serve over HTTP rather
than opening the HTML as a local file. A modern browser with module workers,
WebAssembly and BigInt is required. CI runs the browser suite on Chromium,
Firefox and WebKit through `E1647_BROWSER_ENGINE`; local runs need the
corresponding Playwright browser and OS dependencies.

## JavaScript interface

```js
import { Sandbox } from './client.js';
const sandbox = new Sandbox();
const response = await sandbox.request(source, { operation: 'run', seed: '1' });
const bundled = await sandbox.request(
  { entry: 'main.e', files: { 'main.e': mainText, 'lib.e': libText } },
  { operation: 'run', seed: '1' });
sandbox.cancel(); // Cancels an outstanding request, if any.
```

Operations are `parse`, `check` (the default), and `run`. Parse includes the
native declaration checks. Check adds composition/elaboration and conservative
type checking. Run executes only if those stages return no diagnostics.
A request accepts either one UTF-8 source (at most 256 KiB) or a source
bundle (below). A single-source request still rejects imports, including
imports nested in when members, with the `unsupported_import` error. There is
no filesystem, network, native simulator or user-supplied host callback
exposed to e code. `hdl_load` retains the WASM backend's no-simulator
diagnostic.

## Source bundles (WEB-01)

A bundle is `{ entry, files }`: `files` maps bundle paths to source text and
`entry` names the file to load. Imports resolve only against the bundle's
own paths; nothing else is consulted, so a bundle cannot reach files,
URLs or host state outside itself. Native code uses
`sandbox::evaluate_bundle(entry, files, operation, seed)`.

- **Paths.** Each path is a normalized relative path: 1 to 256 UTF-8 bytes of
  `/`-separated components, none empty, `.` or `..`, and no backslash,
  colon or control character. Anything else fails the request with the
  `invalid_path` error. A repeated path is `duplicate_path`; an entry that
  is not a bundle path is `missing_entry`.
- **Quotas.** At most 64 files (`bundle_limit`). Path and source bytes
  together are limited to 256 KiB (`input_limit`); in the browser the
  encoded bundle, including its 8-byte headers, must also fit the 256 KiB
  input buffer.
- **Resolution.** The browser and the native CLI share one loader
  (`src/imports.rs`). `import a;` in `dir/x.e` loads the bundle path
  `dir/a.e` (a dotted name would also try `dir/a/b.e` and `dir/a-b.e`).
  Imports are collected in source order from every declaration, including
  members nested in `when` blocks. Lookup never falls back to a parent
  directory.
- **Dependency identity and order.** A file's identity is its bundle path.
  Each file loads once, so a file imported twice or from two importers is
  loaded once. Imported declarations precede the importer's own
  (depth-first) and all loaded files share one preprocessor state in that
  order. Bundle files that are never imported are not parsed.
- **Diagnostics.** A module with no matching path reports `E0205`, an import
  that re-enters a file still being loaded reports `E0226` (cyclic imports
  are not supported) and a chain deeper than 64 files reports `E0227`.
  These diagnostics fail the request before composition, like parse
  errors.
- **Determinism.** The response depends only on the bundle contents, entry,
  operation and seed, not on the order of `files`.

Bundle responses add, within response version 1, `entry`, `files` (the
paths actually loaded, in load order, entry last) and a `file` member on
every diagnostic. `file` is the bundle path for parse-stage and import
diagnostics, whose positions are within that file. Diagnostics from later
stages (well-formedness over the merged files, composition, typing and
run) have `file: null`, because their spans carry no file identity yet.
Single-source responses are unchanged and omit these members.

## Host-capability decision (WEB-04)

The browser API deliberately has **no host-capability expansion path** in
version 1: filesystem, network, native simulators and user-supplied host
callbacks are permanent non-goals for this ABI, not missing features
waiting for a transport. Source bundles (WEB-01) do not change this: the
host passes all files up front and imports resolve only inside that
in-memory bundle. e code receives only its sources, deterministic seed and
interpreter state. Hosts that need files, simulators or callbacks
must use the native library API outside the browser sandbox and define their
own trust boundary; they must not add ad-hoc imports to the WASM module.

This decision is tested: the browser/native suite asserts single-source
import rejection, bundle path confinement and the `hdl_load` no-simulator
diagnostic, and the client rejects modules with host imports.

The response has `version: 1`, `operation`, `seed`, `ok`, `output`,
`diagnostics`, `dutErrors`, `coverage` and `error`. Diagnostics contain
`code`, `message` and `start`/`end` positions with byte, line and column.
`ok` requires no API error, no diagnostics and zero failed DUT checks. A
failed DUT check is reported through `dutErrors` even when interpretation
finishes without a fatal diagnostic. `output` preserves the interpreter's
console text; the demo renders all returned content as text.

Coverage is a flat array of group summaries with type/name/unit owner,
samples, grade, basic items/buckets and a derived array for cross/transition
summaries. Each derived entry has name, kind (cross or transition), sources
(in declaration order), samples, goal, weight, totalCombos, grade and a
combinations array of label/hits objects. Each derived entry also carries
`bucketIds`, parallel to `combinations`, identifying the underlying
basic/derived bucket indices (`basic:0`, `derived:2`, `unbucketed`,
`outside`). When the source schema has a finite basic-bucket domain,
`unsampled` lists the allowed combinations that were not observed; it is
null for unbucketed, nested-derived or unbounded domains, and enumeration is
capped at 65536 combinations. Transition sources contains one name; its
labels describe previous/current observations. Nested derived sources are
named, including sources hidden from the reported view. Hidden groups and
items are omitted using the native report filtering. Combinations stay an
array because different bucket identities can render the same label;
duplicate labels are preserved as separate entries. totalCombos is a decimal
string, or null for an ungradeable/overflowing domain; zero remains the
string "0".
Grades follow the native collector and can be null (including zero goals or
empty domains). The derived field is additive within response version 1.
A basic bucket built from a multi-interval range such as `range([0, 3..5])`
reports its envelope as lo/hi and adds an `intervals` array of lo/hi
objects listing the disjoint parts it actually covers; single-interval
buckets omit the field, so it is also additive. A multi-interval real
bucket (`range([0.0, 1.5 .. 2.0])`) does the same with real decimal text,
its envelope bounds and every part closed (`upperInclusive` true). Coverage starts disabled until source config enables it. Seeds,
coverage counters/goals and signed 128-bit bucket bounds are **decimal
strings** to preserve precision; grades are JSON numbers or null. Positions,
API version and DUT counts are JSON numbers. The seed accepts the full u64
range as decimal text, including zero. Pass it as a string to avoid rounding
in the caller before the API receives it.

Pipeline failures resolve to `ok: false`, with diagnostics or `error`.
Client validation, load failures, WASM traps, deadlines and cancellation
reject with `SandboxError` containing `code` and `message`. One Sandbox
accepts one pending request; another request rejects with `busy`. It can be
reused after completion, failure or cancellation.

## Lifetime and limits

Each request creates a disposable module worker and a fresh WASM instance.
The host terminates it after 3000 ms by default; `timeoutMs` accepts integer
values from 5 through 60000. Cancellation terminates it immediately. The
deadline includes fetching and compiling the module. Browsers can delay
timers in background tabs, so this is not a hard real-time guarantee.
The build script sets 16 MiB initial linear memory and a 128 MiB maximum.
Allocation failure/traps discard the worker. The client checks that the
module has zero imports before instantiating it.

JSON results are limited to 1 MiB; excess results become `result_limit`
errors. The API rejects oversized output before building response
components, and checks aggregate component sizes before final envelope
assembly. Serialization and execution can still allocate before those
checks; the linear-memory cap and worker deadline are the outer bounds.
The source string, browser module compilation and browser-owned allocations
sit outside the WASM memory cap. Native `sandbox::evaluate` calls are a
**synchronous trusted-host API**: they do not create a worker, enforce a
wall-clock deadline, or isolate memory/faults. Callers that need cancellation
or deadlines must run the library on their own thread/process and enforce
them there. This is a deliberate version-1 boundary, not a promise of
browser-equivalent isolation. This experimental API is not a security
audit or a resource guarantee for the entire browser process.

## ABI v1

The standalone module exports `memory` and these functions (u32 arguments
and results). Revision 2 is additive: it keeps every revision 1 export and
behavior and adds the bundle exports marked "r2".

| Export | Contract |
| --- | --- |
| `e1647_api_version()` | Returns 1 |
| `e1647_abi_revision()` | r2: returns 2; absent in revision 1 modules |
| `e1647_source_limit()` | Returns 262144 |
| `e1647_bundle_file_limit()` | r2: returns 64 |
| `e1647_alloc(length)` | Registers an owned input buffer; returns pointer or 0 |
| `e1647_free(pointer)` | Releases input; returns 1 if present, else 0 |
| `e1647_execute(pointer, length, operation, seed_lo, seed_hi)` | Returns an owned result handle or 0 at quota; operations 0/1/2 mean parse/check/run |
| `e1647_execute_bundle(pointer, length, operation, seed_lo, seed_hi)` | r2: as `e1647_execute`, but the buffer holds an encoded bundle |
| `e1647_result_ptr(handle)` | JSON UTF-8 pointer, or 0 for unknown handle |
| `e1647_result_len(handle)` | JSON byte length, or 0 for unknown handle |
| `e1647_result_free(handle)` | Releases result; returns 1 if present, else 0 |

Write source bytes into the allocated buffer, then execute with its exact
registered length. The bundle encoding is little-endian: u32 file count,
u32 entry index, then for each file a u32 path byte length, a u32 source
byte length, the path bytes and the source bytes. It must fill the buffer
exactly; truncated, trailing or out-of-range data returns the
`invalid_bundle` error, more than 64 files `bundle_limit` and non-UTF-8
paths or sources `invalid_utf8`. The worker sorts files by path before
encoding and checks the entry, file count and encoded size before
allocating; the WASM side validates all of them again. Execute validates registered pointer/length and UTF-8
before reading the owned slice. Invalid buffers, UTF-8 and operation tags
return JSON API errors. There are eight outstanding input slots and eight
result slots per instance. Always release both kinds; re-read `memory.buffer`
after calls because memory can grow. Released pointers are invalid and may
be reused for later allocations. Never write outside an input buffer or
mutate memory while interpreting; this ABI is for a trusted host wrapper.
The wrapper discards the entire instance after a request.

ABI/response-limit error objects omit operation and seed, and retain version,
ok/output/diagnostics/coverage/dutErrors/error. No state is retained between
JavaScript requests. The shipped build uses default features, including the
bounded native constraint solver rather than the optional solver feature.

## Verification

```sh
npm ci --prefix browser --ignore-scripts
node browser/node_modules/playwright/cli.js install chromium firefox webkit
node scripts/build_browser.mjs
E1647_BROWSER_ENGINE=chromium node scripts/test_browser.mjs
E1647_BROWSER_ENGINE=firefox node scripts/test_browser.mjs
E1647_BROWSER_ENGINE=webkit node scripts/test_browser.mjs
```

CI installs Chromium, Firefox and WebKit with their OS dependencies and runs
the suite once per engine. Local installation can use
`PLAYWRIGHT_BROWSERS_PATH` to select a cache; `E1647_BROWSER_CHANNEL=chrome`
or `msedge` selects an installed Chromium channel. Tests start a loopback-only HTTP
server and close it and the browser afterward. They assert parse/check/run,
full-width seeds, spanned diagnostics, DUT checks, basic coverage,
single-source import rejection, deterministic multi-file bundles, bundle
path confinement, missing/cyclic import diagnostics and bundle quotas,
conditional binding type diagnostics,
retained type-expression diagnostics and execution,
interface implementation contracts and missing-method runtime staging,
composed extension contracts and static declaration/extend ordering,
tick/numeral disambiguation and qualified field/method execution,
method wrapper ordering/replacement, results, suspension and type diagnostics,
derived coverage summaries (nested/hidden sources, duplicate labels, masks,
per-unit ownership and grades, filtered transitions, ungradeable domains and
full-width goals/weights),
constant coverage names/range labels with decoded escapes and exact E0224 errors,
named constant dependencies, inherited/static initializers and arithmetic precision,
alias/sized representations, width boundaries and exact unsupported-width diagnostics,
UTF-8/ABI quotas/releases, zero host imports, memory cap, synchronous guest
deadline, fetch deadline, cancellation/reuse, traps, client errors and demo
text rendering. The timeout/trap probes are independently authored tiny WASM
modules, separate from interpreter fixtures. Report and demo screenshot are
written under ignored `local/browser-sandbox/`. Native fixture tests use the
same independently authored sources. No Specman comparison is claimed.
