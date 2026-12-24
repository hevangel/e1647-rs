-- A keeping constraint over the whole item (`it` alone) is not
-- modelled; it reports E0402 instead of being skipped.
struct item_s {
    value: uint(bits: 3);
};
sequence seq_s using item = item_s, created_driver = driver_u;
extend seq_s {
    !trans: item_s;
    body() is also {
        do trans keeping { it != NULL };
        out("unreached\n");
    };
};
extend sys {
    !driver: driver_u;
};
