# e1647-rs

**An experimental, open-source Rust implementation of tooling for the IEEE 1647 _e_ hardware verification language.**

<p align="center">
  <img src="slopman-logo.png" alt="Slopman: the e wordmark dripping green slop, representing the current state of this repository" width="240">
  &nbsp;&#8594;&nbsp;
  <img src="rustman-logo.png" alt="Rustman: the same e wordmark, clean, representing this repository once enough tokens have been burned" width="240">
  <br>
  <em>Slopman (present) &#8594; Rustman (pending sufficient token expenditure).</em>
</p>

## Status

**Pre-alpha. The implementation target is IEEE 1647-2019. No IEEE conformance
is claimed.**

Today the tool tokenizes, parses, elaborates and executes a declared subset of
the language: seeded-random generation under `keep` constraints, the Table 1
execution phases, time-consuming methods on the clause 13 scheduler, temporal
`expect`/`assume` monitoring, and coverage collection. Selected 2019 additions
run, including static members, interfaces, the template rework,
range-generated fields, `chosen_from`, custom numeric types, tables,
annotations, resource-sharing structs, and the reflection catalogue.

A full type system, full temporal value history, general constraint solving,
and general testbench execution do not exist yet. Every supported claim is
backed by tests; the detailed inventory is in
[spec/STATUS.md](spec/STATUS.md), with the higher-level pipeline summary in
[docs/STATUS.md](docs/STATUS.md) and the staged plan in
[docs/ROADMAP.md](docs/ROADMAP.md).

Two experimental companions sit beside the CLI: a
[browser sandbox](docs/BROWSER_SANDBOX.md) (parse/check/run of one source or an
in-memory multi-file bundle via a WASM API, no native HDL) and a native HDL bridge with an
[explicit xezim qualification profile](docs/HDL_QUALIFICATION.md).

## Goals

- Implement the language from independently developed Rust source code.
- Develop a reproducible conformance corpus for syntax, elaboration, random
  generation, temporal semantics, and coverage.
- Provide a usable CLI first, with an embeddable library and eventual
  WebAssembly target.
- Eventually integrate with open-source HDL simulators (including
  SystemVerilog and VHDL backends) via an explicit simulation API.

## Quick start

Requires a recent stable Rust toolchain supporting edition 2024.

```sh
cargo test
cargo run -- tokens examples/packet.e          # tokenize (does not parse)
cargo run -- parse examples/packet.e           # parse and print the AST or diagnostics
cargo run -- elab examples/methods_types.e     # fold like/extend, print the types
cargo run -- run --seed 1 examples/reference_subset.e  # execute sys.run()
```

With Docker, no local Rust toolchain is needed, and the pumpkin solver feature
can be verified on machines without a C compiler:

```sh
docker compose build                # build the toolchain image
docker compose run --rm verify      # fmt + clippy + tests, all features
docker compose run --rm demo        # run and elaborate the example programs
docker compose run --rm mixed       # mixed e + SystemVerilog testcase (xezim)
docker compose run --rm qualify-hdl # assert the explicit xezim VPI profile
docker compose run --rm toolchain   # interactive shell in the container
```

### Running programs

`run` executes the built-in `sys` unit's `run()` methods. Every run takes an
explicit `--seed` and is fully deterministic per backend. By default `gen` is a
rejection sampler; translatable `keep` constraints solve instead — linear ones
through the backend conjunction solver (the `solver-pumpkin` cargo feature),
non-linear polynomial ones through a feature-independent bounded enumeration
solver — and everything else falls back to rejection sampling (see
`src/interp.rs` for the exact semantics and its honest limits). An unsized
`int`/`uint` solver domain is 31 bits, so a solver `Unsat` is reported only
when it also holds over the 32-bit type; otherwise `gen` samples.
`all_different` over fields or a scalar list, list `sum` against a constant and
`is_a_permutation` of integer constants are supported global constraints.

```sh
e1647 run --solver enumerate <source.e>  # bounded integer enumeration, including linear problems
e1647 run --solver pumpkin <source.e>    # Pumpkin backend (solver-pumpkin builds)
```

`auto` is the default solver; unsupported problems fall back to seeded runtime
sampling. Rust callers can supply a `SolverBackend` to
`interp::run_with_solver`.

`hdl_load(file, top)` uses the platform default simulator. Supply a third string
argument to select a registered backend, for example
`hdl_load("counter.sv", "top", "xezim")` on native builds. Unknown names report
the available backends.

## Repository layout

| Path | Contents |
| --- | --- |
| `src/` | The Rust crate (`lexer`, `ast`, `diagnostic`, `parser`, `check`, `elab`, `builtins`, `interp`, `solve`, `hdl`) and the `e1647` CLI |
| `spec/` | Implementation status inventory and specification-oriented notes |
| `docs/` | Architecture, roadmap, status summary, references and the verification log |
| `examples/` | Small e-language sources used by tests and the CLI |
| `tests/` | Integration tests and `tests/fixtures/` diagnostic fixtures |
| `c/` | The VPI control bridge for mixed e + SystemVerilog testcases (simulated by xezim) |
| `qualification/` | Reference-run corpus and probes ([qualification/README.md](qualification/README.md)) |
| `browser/` | The experimental browser sandbox client |
| `external/` | Pinned read-only reference repositories (see [external/README.md](external/README.md)) |
| `Dockerfile`, `compose.yml` | The toolchain container (see Quick start) |
| `AGENT.md` | Guidelines for the AI agents that author this repository |
| `slopman-logo.png`, `rustman-logo.png` | The project mascot, present and prospective |

## Documentation

- [spec/README.md](spec/README.md) — index of the specification and status
  material, including the detailed feature inventory.
- [spec/REMAINING_WORK.md](spec/REMAINING_WORK.md) — task-level plan for the
  documented remaining gaps, with dependencies and acceptance criteria.
- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) — design and stage boundaries.
- [docs/STATUS.md](docs/STATUS.md) — what runs today, pipeline by pipeline.
- [docs/ROADMAP.md](docs/ROADMAP.md) — staged plan and migration checkboxes.
- [docs/VERIFICATION.md](docs/VERIFICATION.md) — verification log and
  reference-simulator evidence.
- [docs/RUNTIME_CONFIG.md](docs/RUNTIME_CONFIG.md) - the `set_config`
  categories and options the runtime accepts.
- [docs/COVERAGE_DATABASE.md](docs/COVERAGE_DATABASE.md) - the project-owned
  `.ucd` coverage database format, including `e1647 run --ucd-load/--ucd-save`.
- [docs/REFERENCES.md](docs/REFERENCES.md) — lawful access to the IEEE 1647
  standard and external references.
- [qualification/README.md](qualification/README.md) — the Specman
  qualification corpus and recorded reference runs.

## Contributing

All changes are made by AI coding agents and land through reviewed pull
requests — see [CONTRIBUTING.md](CONTRIBUTING.md). Agents follow
[AGENT.md](AGENT.md). Verification before any pull request:

```sh
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
```

Reference runs against the Cadence Specman implementation use
[EDA Playground](https://www.edaplayground.com). Credentials are read from a
gitignored `.env` file (copy `.env.example`); they must never be committed. The
automation playbook lives at
[skills/edaplayground/SKILL.md](skills/edaplayground/SKILL.md).

## Standards and trademarks

This is an independent project targeting the IEEE 1647 _e_ language. The IEEE
standard is copyrighted and must be obtained through appropriate channels;
this repository does not redistribute the standard or proprietary Specman
software.

**Specman®** is a registered trademark of Cadence Design Systems, Inc. This
project is not affiliated with, sponsored by, or endorsed by Cadence Design
Systems, Inc. References to Specman, if any, are descriptive only.

## License

Licensed under [Apache-2.0](LICENSE).

Contributions should be independently authored, without copying proprietary
compiler/runtime code or proprietary verification libraries.
