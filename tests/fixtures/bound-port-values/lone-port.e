-- A simple port with no hdl_path() and no bound partner has nothing
-- that supplies its value: E0401. A port bound only to `empty` is the
-- same (LANG-20).
unit lone_u {
    p: in simple_port of bit is instance;
    keep bind(p, empty);
};
extend sys {
    l: lone_u is instance;
    run() is also { out(l.p$, "\n"); };
};
