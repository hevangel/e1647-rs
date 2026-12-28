-- Bound event ports share their occurrences (9.13): an `emit` on one
-- port of a bound set makes every other event port of the set occur in
-- the same cycle, through `do_bind_unit()` edges across instances and
-- `keep bind(p, q)` edges inside a unit, transitively. A port bound to
-- `empty`, or one `disconnect()`ed, is reached by nothing.
unit leaf_u {
    ev: in event_port is instance;
    !hits: uint;
    on ev$ { hits += 1; };
};
unit hub_u {
    ev: in event_port is instance;
    mirror: in event_port is instance;
    alone: in event_port is instance;
    keep bind(ev, mirror);
    keep bind(alone, empty);
    !hits: uint;
    !mirrored: uint;
    !lonely: uint;
    on ev$ { hits += 1; };
    on mirror$ { mirrored += 1; };
    on alone$ { lonely += 1; };
};
extend sys {
    a: leaf_u is instance;
    b: hub_u is instance;
    c: leaf_u is instance;
    connect_ports() is also { do_bind_unit(a, b); };
    run() is also {
        emit a.ev$;
        out(a.hits, " ", b.hits, " ", b.mirrored, " ", c.hits, " ", b.lonely, "\n");
        emit b.mirror$;
        out(a.hits, " ", b.hits, " ", b.mirrored, " ", c.hits, " ", b.lonely, "\n");
        emit b.alone$;
        out(a.hits, " ", b.hits, " ", b.mirrored, " ", c.hits, " ", b.lonely, "\n");
        a.ev.disconnect();
        emit b.ev$;
        out(a.hits, " ", b.hits, " ", b.mirrored, " ", c.hits, " ", b.lonely, "\n");
        emit a.ev$;
        out(a.hits, " ", b.hits, " ", b.mirrored, " ", c.hits, " ", b.lonely, "\n");
    };
};
