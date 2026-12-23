-- `keep bind` does not compare port kinds, but a set that mixes simple
-- and event ports has no shared value: reported at elaboration as E0427
-- (LANG-20 on access, LANG-28 at elaboration).
unit mix_u {
    d: inout simple_port of bit is instance;
    ev: in event_port is instance;
    keep bind(d, ev);
};
extend sys {
    m: mix_u is instance;
};
