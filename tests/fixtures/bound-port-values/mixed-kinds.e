-- `keep bind` does not compare port kinds, but a simple port bound to
-- an event port has no shared value: writing it reports E0427
-- (LANG-20).
unit mix_u {
    d: inout simple_port of bit is instance;
    ev: in event_port is instance;
    keep bind(d, ev);
};
extend sys {
    m: mix_u is instance;
    run() is also {
        m.d$ = 1;
        out("unreached\n");
    };
};
