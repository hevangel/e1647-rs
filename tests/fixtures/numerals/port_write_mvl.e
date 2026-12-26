-- An MVL vector can be written to a simple port (HDL-03). Here the bound
-- pair has no hdl_path, so the interpreter holds the value; with a path the
-- vector goes to the simulator bridge (tests/fixtures/hdl-profile/vector.e).
unit mon_u {
    p: out simple_port of uint is instance;
    q: in simple_port of uint is instance;
    keep bind(p, q);
};
extend sys {
    m: mon_u is instance;
    run() is also {
        m.p$ = 3;
        out(m.q$, "\n");
        m.p$ = 4'b1x01;
        out(m.q$, "\n");
    };
};
