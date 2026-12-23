//! GEN-16: shapes native generation used to miss on some seeds. The default
//! build has no Pumpkin backend, so the 6-bit and 8-bit relations reached
//! rejection sampling (about 1 hit in 256 draws for the 6-bit shape), and a
//! list-size constraint in the same struct kept the whole constraint list
//! away from the solver.

use e1647::solve::Solver;

fn run(source: &str, seed: u64, solver: Solver) -> e1647::interp::RunResult {
    let parsed = e1647::parser::parse(source);
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let elaborated = e1647::elab::elaborate(&parsed.declarations);
    assert!(elaborated.diagnostics.is_empty());
    e1647::interp::run_with_solver(&elaborated, seed, &solver)
}

/// `Auto` sweeps every seed; `Enumerate` walks the whole candidate space
/// per solve (about 0.3 s in a debug build for the 6-bit shapes), so it
/// gets a handful of seeds.
fn sweep(source: &str, seeds: u64) {
    for (solver, count) in [(Solver::Auto, seeds), (Solver::Enumerate, 4)] {
        for seed in 1..=count {
            let result = run(source, seed, solver);
            assert!(
                result.diagnostics.is_empty(),
                "{solver:?} seed {seed}: {:?}",
                result.diagnostics
            );
            assert_eq!(result.output, "ok=20\n", "{solver:?} seed {seed}");
        }
    }
}

#[test]
fn six_bit_relations_solve_for_every_seed() {
    sweep(include_str!("fixtures/generation-fallbacks/six-bit.e"), 60);
}

#[test]
fn eight_bit_relations_beyond_the_enumeration_cap_solve_for_every_seed() {
    sweep(
        include_str!("fixtures/generation-fallbacks/eight-bit.e"),
        60,
    );
}

#[test]
fn list_size_beside_six_bit_relations_solves_for_every_seed() {
    sweep(
        include_str!("fixtures/generation-fallbacks/list-size.e"),
        60,
    );
}

#[test]
fn an_unsatisfiable_wide_relation_is_reported_not_sampled() {
    // `next` cannot equal `addr + 1` inside [0, 5] when addr >= 200.
    let source = "<'\nstruct s {\n    addr: uint(bits: 8);\n    next: uint(bits: 9);\n    \
        data: uint(bits: 8);\n    keep addr >= 200;\n    keep next == addr + 1;\n    \
        keep next <= 5;\n    keep data < addr;\n};\nextend sys { run() is also { var x: s; gen x; }; };\n'>\n";
    let result = run(source, 1, Solver::Auto);
    assert!(
        result.diagnostics.iter().any(|d| d.code == "E0407"),
        "{:?}",
        result.diagnostics
    );
}
