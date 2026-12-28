-- Calls through an out method port are checked against the method_type
-- before run time: argument types and counts (LANG-27).
method_type m_t(x: int, s: string): int;
unit u {
    p: out method_port of m_t is instance;
    bad_type() is { var n: int = p$("text", "s"); out(n); };
    bad_count() is { var n: int = p$(1); out(n); };
    good() is { var n: int = p$(1, "s"); out(n); };
};
extend sys {
    w: u is instance;
    f() is { var n: int = w.p$(1, 2); out(n); };
    g() is { var n: int = w.p$(1, "s", 3); out(n); };
};
