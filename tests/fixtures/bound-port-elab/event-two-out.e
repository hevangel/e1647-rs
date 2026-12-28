-- Implementation decision (LANG-26): the one-driver rule also covers
-- event ports; two `out` event ports in a bound set report E0428.
unit ev_u {
    a: out event_port is instance;
    b: out event_port is instance;
    keep bind(a, b);
};
extend sys {
    m: ev_u is instance;
};
