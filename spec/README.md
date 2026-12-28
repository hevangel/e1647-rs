# Specification and status notes

This folder holds the specification-oriented material that used to bloat the
project README: the detailed implementation inventory and the working notes
that back it. It is written for contributors (human reviewers and AI agents)
who need the exact scope of a claim.

- [STATUS.md](STATUS.md) — the detailed feature inventory: execution and
  methods, temporal/event semantics, the type system, list queries, coverage,
  the browser sandbox and the HDL bridge. Every claim must stay matched by
  tests.
- [REMAINING_WORK.md](REMAINING_WORK.md) — the dependency-ordered task
  breakdown for every documented remaining gap, with acceptance criteria
  and a separate list of deliberate scope boundaries.
- [NAME_RESOLUTION.md](NAME_RESOLUTION.md) — TS-01 design for one binding
  model across checking, elaboration and runtime.
- [TEMPORAL_TIMELINES.md](TEMPORAL_TIMELINES.md) — TMP-01 design for
  occurrence/sample identity and event-specific timelines.
- [UNSUPPORTED_NAMES.md](UNSUPPORTED_NAMES.md) — the reproducible static
  inventory of E0405/E0419 fallback sites and the E0419 name registries,
  mapped to those task IDs; regenerate it with
  `python3 scripts/unsupported_names.py --write`.
- [../docs/STATUS.md](../docs/STATUS.md) — the higher-level, pipeline-by-
  pipeline status summary.
- [../docs/ARCHITECTURE.md](../docs/ARCHITECTURE.md) — design and stage
  boundaries.
- [../docs/ROADMAP.md](../docs/ROADMAP.md) — staged plan and IEEE 1647-2019
  migration checkboxes.
- [../docs/e1647-rs_IEEE1647-2019_migration_plan.md](../docs/e1647-rs_IEEE1647-2019_migration_plan.md)
  — the task-level migration plan with clause references and test cases.
- [../docs/REFERENCES.md](../docs/REFERENCES.md) — lawful access to the IEEE
  1647 standard and external references.
- [../qualification/README.md](../qualification/README.md) — the Specman
  qualification corpus and recorded reference runs.

Rules for this folder:

- **Honest staged claims.** Tokenizing is not parsing; parsing is not type
  checking; type checking is not elaboration; none of these are simulation.
  Keep [STATUS.md](STATUS.md), [REMAINING_WORK.md](REMAINING_WORK.md), the
  README status line, the roadmap checkboxes and the CLI help accurate in
  the same change that moves them.
- **Lawful references only.** Cite the IEEE standard by clause; never commit
  its text, proprietary Specman output, or proprietary library sources.
