-- An `in` and an `out` event port may be bound (no diagnostic).
unit ev_u {
    a: out event_port is instance;
    b: in event_port is instance;
    keep bind(a, b);
};
extend sys {
    m: ev_u is instance;
};
