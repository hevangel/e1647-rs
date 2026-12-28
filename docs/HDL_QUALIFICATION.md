# Explicit xezim VPI qualification profile

This profile exercises real SystemVerilog simulation through the native e
interpreter and the independently authored C VPI bridge. It is not a Specman
comparison or a claim of general IEEE 1647/1800 event ordering. The interpreter
still advances its own virtual scheduler separately from explicit `hdl_run`
unless the program calls `hdl_sync` (below).

## Qualified observations

The runner checks xezim 0.11.3, revision `058f2bba` (the full source pin is
`058f2bba58648452e5799d17572356ebcae7d163` in Dockerfile). It checks:

- Explicit `hdl_load(design, top, "xezim")` selection in the positive profile
  and default backend selection in the two-argument counter examples.
- Signed 32-bit transfers, quoted paths and direct hdl_get/hdl_set calls.
- Three driven rising edges, settled counter values after explicit one-tick
  advances, zero-delay completion and repeated finish.
- Exact observations before and after zero-tick and one-tick steps. A clock
  edge driven by e triggers both immediate and one-tick-delayed nonblocking
  assignments in SystemVerilog. The trace checks the edge's simulation tick
  as well as the values seen by e.
- Every wired `@sim` trigger form sampled from a live session at the
  virtual cycle boundaries (`sim-triggers`, TMP-08): an `or` list of edge
  items, `cycle @sim`, a `true(exp)` level on a simulated counter, and
  grouped `and`/`or` guards (including one group mixing both, TMP-10), with
  exact per-step output. The same fixture
  runs against an injected history in tests/hdl_profile.rs and must print
  the same `.out`.
- Both repository counter examples, including simple_port access, with exact
  five-cycle output. A printed MISMATCH cannot pass just because exit was zero.
- Missing signals, X/Z reads, wide signals, out-of-range writes and whitespace/
  newline paths, with exact E0408 diagnostics and nonzero exit codes.
- Integer writes (HDL-03, `port-write` fixture): 32-bit values above
  `0x7fff_ffff` and writes to 40- and 64-bit signals, with exact read-back.
- Vector transport (HDL-03, `vector` fixture and the raw `CAPS`/`GETV`/`SETV`
  commands): X/Z and 64-bit port reads, a 64-bit MVL write with read-back, and
  exact rejection of mismatched widths, counts and digits. Passed against
  xezim in CI; see "Vector transport" below.
- Raw bridge rejection of invalid integers/delays, trailing arguments and
  overlong command lines, with the same session-negotiated reply framing
  used by Rust. Rejected writes leave the initial value unchanged.
- Reserved-looking design output (untagged READY/OK/VAL/ERR/BYE text,
  wrong-tag frames, and an unterminated final line) cannot satisfy or
  corrupt the native transport handshake.
- Owned simulator descendants are cleaned up on timeout, transport error,
  Drop and checked finish in ordinary standalone sessions.
- VCD declarations, widths, one-picosecond timescale, exact clock/counter/word
  transitions and final tick 9. HDL code coverage must show nine covered
  statements, three executions of the always block and three clock rises/falls.
  This is HDL code coverage, separate from e cover-group collection.

The report fingerprints simulator/interpreter/bridge binaries and owned
fixtures/implementation files. It retains the staged owned design, VCD and HDL
coverage JSON alongside the report. Reports contain no raw subprocess output.
Generated data stays under ignored local/; do not commit simulator output dumps.
The simulator version is observed from the executable, not inferred from an
image tag. These fingerprints are provenance, not build attestation.

## Reproduce

Build the current Dockerfile before using the compose service; an older local
image carrying the same tag may lack xezim or the revised bridge/Python runtime.

```sh
docker compose build
docker compose run --rm qualify-hdl
```

The service builds the current native interpreter and runs:

```sh
python3 scripts/qualify_hdl.py --native /opt/target/debug/e1647 \
  --report local/hdl-profile/report.json
```

For an existing Linux image containing the pinned xezim and its headers, build
the bridge and interpreter there, then run the same script. The observed
extended image was `ai-hw-engineer-extended:dev`, image ID
`sha256:2c2d7265c7d157ac99201232025af5faf975221693a7ebdc4aba80df8c031f54`.
It supplied xezim 0.11.3 and rustc 1.99.0. `/workspace` was a read-only mount
of this branch and `/artifacts` an ignored writable host directory:

```sh
cc -Wall -Wextra -Werror -shared -fPIC -I/opt/xezim/include \
  -o /artifacts/bridge.so c/xezim_bridge.c
cargo build --locked --target-dir /artifacts/target --bin e1647
E1647_XEZIM_BRIDGE=/artifacts/bridge.so python3 scripts/qualify_hdl.py \
  --native /artifacts/target/debug/e1647 --report /artifacts/qualification.json
```

A different simulator revision fails the profile instead of silently passing
under another identity. The runner requires Linux, Python 3 and absolute work
paths containing only letters, digits, `/_.-`. It creates a separate process
group per invocation and kills that group on its 15-second outer timeout.
Owned Rust subprocess tests and Python artifact-oracle tests are portable
mechanical checks. The separate check-hdl-profile CI job builds the pinned
simulator/current bridge image and runs real simulation. It retains the owned
profile report, staged inputs, VCD, HDL coverage and concrete image/tool identity
for seven days.

## Dockerfile and Compose verification, 2026-11-15

The current Dockerfile was built and its actual Compose services executed.
The local tag `e1647-rs-toolchain:hdl-profile` preserved the pre-existing
`:latest` image. The resulting image identity was
`sha256:a301937544b5ba48a37c2315187ff192f1c46be848fcb1ebdf4ef905bdee8d2d`.
The floating rust:1-slim base resolved to
`sha256:cc9edbcadf2c27013a642b1d1bb7504e26b1142d6b5ebe58f64cf2eb2bc128ae`.
This image reported Rust/Cargo 1.100.0, Python 3.13.5, GCC 14.2.0 and the
same pinned xezim 0.11.3 revision. Runtime library resolution succeeded.

```sh
docker build --tag e1647-rs-toolchain:hdl-profile .
```

An ignored local override selected only that image for the two services:

```yaml
services:
  qualify-hdl:
    image: e1647-rs-toolchain:hdl-profile
  verify:
    image: e1647-rs-toolchain:hdl-profile
```

Using that override, `docker compose -f compose.yml -f <override> run --rm
qualify-hdl` passed all eight cases, raw bridge assertions, exact VCD transitions
and HDL coverage assertions. The verify service passed `cargo fmt --all --
--check`, `cargo clippy --all-targets --all-features -- -D warnings` and
`cargo test --all-targets --all-features`: 513 passed, 0 failed, 0 ignored
across 27 binaries. Default-feature Windows checks separately passed all
504 tests. Generated reports/artifacts remained under ignored local/.

These observations qualify a concrete build; they do not promise identical
image bytes from future floating-base or upstream dependency resolutions.
Each newly built image must pass the profile. No simulator pin was changed.
Use the non-login shell in the Compose commands: a login shell can replace
the Dockerfile's PATH and hide otherwise installed tools.

## Bridge contract and limits

The UTF-8 line protocol starts with a `SESSION <tag>` negotiation on stdin.
The tag is random per native Rust session. Every bridge reply is then framed
as `E1647/1 <tag> <payload>` and preceded by a newline so an unterminated
line of design output cannot share the frame's line. `READY`, `OK`, `VAL`,
`ERR` and `BYE` are payloads inside this namespace, not bare line prefixes.
Untagged design output is ignored even when it exactly resembles a legacy
reserved reply; only a malformed or out-of-order frame carrying this
session's tag is a protocol error.

The tag defends against design output, including accidental reserved-looking
text; it is not an authentication boundary against a design that
deliberately reads the simulator's stdin. Commands and the handshake share
that stdin channel.

Startup and each complete command handshake have a 30-second deadline.
`E1647_XEZIM_TIMEOUT_MS` accepts 1..300000. RUN's OK and READY share a deadline;
ERR fails immediately. A line is limited to 16 KiB, skipped/response text per
exchange to 1 MiB, and the reader queue to eight lines. Transport/bridge errors
close and reap the owned child and preserve the failure for later operations.
On Unix each session is spawned into its own process group and timeout, error,
Drop and checked-finish paths kill that group, so owned simulator descendants
do not survive. Non-Unix targets use the direct-child kill/reap fallback and
do not promise descendant-tree cleanup. The qualification runner also keeps
its independent outer process-group timeout.

For the pinned xezim backend, RUN acknowledges registration with OK. READY
comes from `cbReadWriteSynch` at the target tick, after active work and due
nonblocking assignments (NBA) have settled. e can read those values and
issue another SET from that writable checkpoint. `hdl_run(0)` settles due
work at the current tick. `hdl_run(1)` also advances one tick and exposes
updates due there. A read immediately after driving a clock, before any
step, can still observe the previous value. The e virtual scheduler advances
independently.

### Scheduler synchronization (HDL-02)

`hdl_sync(ticks)` ties the two schedulers together; it is a project routine,
not part of IEEE 1647. From then on each e virtual cycle boundary runs the
simulator `ticks` ticks (a positive integer), and no `hdl_run` is needed.

- Time: one e cycle is `ticks` simulator ticks, counted from the call.
- Order at a boundary: e rules take the closing cycle's samples, the
  simulator runs to the post-NBA checkpoint, `@sim` events are sampled and
  their `on` blocks run, then eligible TCMs take their turns.
- Writes go to the simulator at once and take effect in the next run; a read
  sees the values of the last checkpoint.
- Run control: the simulator advances only while e cycles pass. It stops
  when the e run phase ends; `hdl_finish` closes the session and ends the
  synchronization. `hdl_run` while synchronized is `E0920`. A failed step is
  `E0408`, reported once, and ends the synchronization.

The `sync` fixture runs a free-running HDL clock with no hand-scheduled step;
tests/hdl_profile.rs runs its injected-history twin. Native unit tests pin
the call order with a test backend. The live half runs only in CI, where it
passed at 39c9236 (runs 52207676116 and 52207674482).

### Event-ordering contract (HDL-04)

The `event-ordering` fixture pins the observable ordering across several
signals in one snapshot:

- a write before `hdl_run(0)` is not visible to an immediate read;
- the first zero-delay step settles due active/NBA work at the current tick;
- a repeated zero-delay step is idempotent;
- `hdl_run(1)` advances to the next tick and exposes updates due there,
  including delayed nonblocking assignments;
- a write after a tick, followed by a one-tick step, exposes the next edge's
  values at the same post-NBA checkpoint.

The fixture is part of the real xezim profile. It does not claim general
IEEE 1647/1800 event ordering.

Signal paths contain 1..511 printable ASCII bytes without whitespace. The
integer commands `GET` and `SET` (and so `hdl_get`/`hdl_set`) transport
vpiIntVal, explicitly rejecting signals outside 1..32 bits, X/Z reads and
writes outside signed 32-bit range. A 32-bit high bit is read as a signed
integer. Ports and `'path'` expressions carry wider and X/Z signals through the
vector commands below.
Rejected local paths/values send no command. The C bridge preserves the high/low halves
of unsigned 64-bit delays, while the current e CLI accepts nonnegative i64
delays. Actual simulator behavior beyond the profile's 0/1 steps is not
qualified here, including the simulator's own maximum-time limits.

**Delay boundary (HDL-05).** The e-level API accepts nonnegative `i64`
delays and rejects negative values with E0402 before contacting a
simulator. The C bridge preserves unsigned 64-bit delay halves, and the
session protocol test pins both `0` and `u64::MAX` framing. Values above
the simulator's own maximum time are a simulator-specific failure outside
this profile's claims; the profile does not pretend to qualify them.

### Vector transport (HDL-03)

Packed vectors and X/Z values travel through an additive extension of the
line protocol. The integer commands and their replies are unchanged, byte for
byte, so existing fixtures keep their behavior. Three commands are new:

| Command | Reply |
| --- | --- |
| `CAPS` | `CAPS vector=<max width>` (more `key=value` fields may follow; the Rust side ignores unknown ones) |
| `GETV <path>` | `VECT <width> <digits>` |
| `SETV <path> <width> <digits>` | `OK` |

`<digits>` is one character per bit, most significant bit first. `GETV`
answers `0`, `1`, `x` or `z`, the states `vpiBinStrVal` reports. `SETV`
accepts `0`, `1`, `x`, `z` in either case. The shipped bridge handles
1..256 bits and advertises that with `CAPS`; the Rust side caps any
advertised limit at 1024 bits (`hdl::MAX_VECTOR_WIDTH`), and e values reach
4096 bits (`numeral::MAX_WIDTH`), so a wider vector is rejected at the port
with an E0408 naming the limit. A `SETV` width must equal the signal's width
exactly; the bridge never pads, truncates or partially applies a write.

Negotiation is lazy and cheap. The Rust session sends `CAPS` the first time
a port reads or writes a vector and caches the answer. A bridge that
predates the extension answers `ERR unknown command`; that one reply means
"integers only" and, unlike other errors, does not end the session. A port
read on such a bridge uses `GET` alone, and a vector write reports that the
bridge carries integers only (E0408).

Port boundary (`simple_port`, `port$`):

- A read asks for a vector (`GETV`) when the bridge advertises vectors. A
  signal of at most 32 bits with every bit known is then read again with
  `GET`, so it yields the same integer as before. Anything else yields a
  `Value::Mvl`: a signal wider than 32 bits (even if all bits are known) or
  one holding an `x` or `z` bit, including a single X/Z bit as a 1-bit
  vector.
- A write of a `Value::Mvl` sends `SETV`. The e states `MVL_L` and `MVL_H`
  are written as their levels `0` and `1`. `MVL_U`, `MVL_W` and `MVL_N` have
  no VPI spelling and are rejected before anything is sent.
- When the port's element type has an explicit width (`uint(bits: N)`,
  `bit`, `byte`, `nibble`), a vector of another width reports E0800, on
  reads and writes. A plain `uint` or `int` accepts any width. `bool`,
  `real` and `string` ports take no vector (E0429). An `in` port still
  rejects e writes (E0428).
- A `'path'` signal expression reads and writes like a port, without an
  element type: a read yields an integer or a `Value::Mvl`, and a write takes
  either.
- `hdl_get` and `hdl_set` read and write like a `'path'` expression
  (HDL-09): `hdl_get` yields an integer or a `Value::Mvl`, and `hdl_set`
  takes either. The `wide` and `mvl` fixtures pin both.
- Event-port edge sampling reads like a port, so a single X or Z bit is a
  sample. A signal of two or more bits with no integer value is an E0408.
- A bound set of ports with no `hdl_path()` holds a written vector in the
  interpreter as given; the explicit-width check above still applies to the
  write.

### Integer writes (HDL-03)

A plain integer written to a simple port or a `'path'` expression (a known
based literal such as `64'h1` is an integer) depends on the signal's width.
When the bridge advertises vectors, the session reads the width with `GETV`
before each such write. A signal of at most 32 bits takes a signed 32-bit
value with `SET`. A 32-bit signal also takes values up to `0xffff_ffff`, and a
wider signal takes any value that fits it; both go through `SETV`, zero- or
sign-extended. A value that does not fit is an E0408 and nothing is written.
A bridge without `CAPS` takes `SET` alone, and the E0408 says that it carries
integers only. A signal wider than 256 bits cannot be read or written: the
bridge's refusal is an E0408 and the session stays usable.

The injected history carries the same values (`InjectedSignals::at_vector`,
`SignalSource::set_vector`, `SignalSource::write_integer`,
`SignalSource::read`) and applies the live rules. A known injected vector of
at most 32 bits reads as an integer, signed at exactly 32 bits like `GET`.
Writes wider than 256 bits, writes of `MVL_U`/`W`/`N`, a vector of another
width than the signal's are rejected. The history learns a signal's width from vectors recorded
for it, else from the port's explicit element width. With neither it takes
only values of up to 32 bits and cannot apply a narrower signal's limit, so
twins declare wide signals with `at_vector`.

Evidence and its limits. Portable and run in every build: the owned
transport doubles (`CAPS` answered, absent, malformed and failing; `GETV`
and `SETV` framing, limits and malformed replies), the injected-history
tests (`tests/hdl_vector.rs`, the `hdl::tests` module), the `numerals`
port fixtures, and the injected twin of the live `vector` profile fixture in
`tests/hdl_profile.rs`. The C change was compiled with `-Wall -Wextra -Werror`
and its command handling was run against a stub VPI table, which checks the
parsing, bounds and replies but not xezim. The live half, meaning the real
`CAPS`/`GETV`/`SETV` replies from xezim, the `vector` fixture and the raw
bridge commands in `scripts/qualify_hdl.py`, runs only in the CI job
`check-hdl-profile`. That job passed with exact output at 8ec6412 (runs
52058996588 and 52058991252). The `port-write` case (integer writes to 32-,
40- and 64-bit signals, with its injected twin in `tests/hdl_profile.rs`)
passed in the same job with the `vector` fixture at d52901a (runs 52181589744
and 52181586779).

`MVL_U`, `MVL_W` and `MVL_N` are permanently rejected on writes: VPI binary
strings have no spelling for them, and mapping them to `x` would change the
value silently. Signals wider than 256 bits are permanently outside the
shipped bridge's profile; the `wider` fixture pins that the refusal leaves the
session usable (HDL-09). The live `mvl`, `wide`, `overflow` and `wider`
cases run only in CI, where they passed at 39c9236 (runs 52207676116 and
52207674482).

New diagnostic: E0800, a vector width that differs from the port's declared
bit width.

`E1647_XEZIM_WAVE=1` enables xezim's waveform instrumentation; 0/unset leaves
it off. The HDL design still selects its dump path. The profile uses owned
$dumpfile/$dumpvars actions and XEZIM_CODE_COVERAGE/XEZIM_COV_DB settings.
`hdl_finish` checks BYE and successful child exit, reports failure as E0408 and
reaps the process. The public native shutdown surface is checked-only:
`HdlSession::finish_checked`, `SignalSource::finish_checked` and
`Simulator::finish_checked`; the legacy error-ignoring Rust `finish()` entries
are removed. `NullSimulator` returns `Ok(())` from checked finish. `Drop` is
only a best-effort cleanup safety net because it cannot report diagnostics.
Static methods, on-action restrictions, general
HDL event ordering, VHDL/VHPI, arbitrary signal types and browser runtime support
remain outside this qualification.
