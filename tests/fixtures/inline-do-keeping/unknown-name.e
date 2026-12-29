-- A bare name that is neither an item field nor visible in the `do`'s
-- scope stays unresolved, and E0745 reports it before the run.
struct item_s {
    value: uint(bits: 3);
};
sequence seq_s using item = item_s, created_driver = driver_u;
extend seq_s {
    !trans: item_s;
    body() is also {
        do trans keeping { value == nowhere };
        out("unreached\n");
    };
};
extend sys {
    !driver: driver_u;
};
