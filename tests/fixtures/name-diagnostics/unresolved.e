// TS-11: names that nothing declares are reported where they are written,
// also in code that never runs.
struct s {
    event tick;
    !x: uint;
    dead() is {
        print missing;
        missing_target = 1;
        nothing_here();
        var y: uint = Nope::count;
    };
    on tick { x = absent; };
};
