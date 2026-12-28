// GEN-22: implementation decision. A child unit whose constraints have
// no solution makes the implicit generation of sys report E0407 and
// stop generating, exactly like an unsatisfiable explicit gen or an
// unsatisfiable sys field. The run itself continues (the implicit gen
// failure is a report, not a fatal error): fields generated before the
// failure keep their values (`p`, and the unit above the failing child),
// and fields of units generated after it stay at their defaults.
unit lane_u {
    width: uint(bits: 4);
    keep width > 9;
    keep width < 5;
};
unit top_u {
    p: uint(bits: 4);
    keep p == 3;
    lane: lane_u is instance;
};
unit later_u {
    q: uint(bits: 4);
    keep q == 6;
};
extend sys {
    top: top_u is instance;
    later: later_u is instance;
    run() is also {
        out("p=", top.p, " q=", later.q, "\n");
    };
};
