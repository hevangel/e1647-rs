-- `it.f` must name a field of the item type: the type checker reports
-- the unknown member statically.
struct item_s {
    value: uint(bits: 3);
};
sequence seq_s using item = item_s, created_driver = driver_u;
extend seq_s {
    !trans: item_s;
    body() is also {
        do trans keeping { it.missing == 1 };
    };
};
extend sys {
    !driver: driver_u;
};
