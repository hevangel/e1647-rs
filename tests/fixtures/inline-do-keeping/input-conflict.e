-- An enclosing input that contradicts the item type's own `keep`
-- makes the `do` unsatisfiable: E0407, and the body stops there.
struct item_s {
    value: uint(bits: 3);
    keep value < 4;
};
sequence seq_s using item = item_s, created_driver = driver_u;
extend seq_s {
    !trans: item_s;
    body() is also {
        var wanted: uint = 6;
        do trans keeping { .value == wanted };
        out("unreached\n");
    };
};
extend sys {
    !driver: driver_u;
};
