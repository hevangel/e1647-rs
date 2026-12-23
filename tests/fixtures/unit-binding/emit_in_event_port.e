-- LANG-28 decision: `emit` on an `in` event port is allowed. The HDL
-- side drives an `in` port; e code emitting it stands in for that
-- trigger (no diagnostic, `on` blocks run).
unit ev_u {
    i: in event_port is instance;
    !hits: uint;
    on i$ { hits += 1; };
    run() is also {
        emit i$;
        out("hits=", hits, "\n");
    };
};
extend sys {
    u: ev_u is instance;
};
