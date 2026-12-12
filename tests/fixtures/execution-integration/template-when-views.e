type mode_t: [alpha, beta];

template struct packet_s of (<value'type>, <count'exp>: uint) {
    !mode: mode_t = alpha;
    when alpha'mode {
        data: <value'type>;
        keep data == <count'exp>;
        !total: uint = <count'exp>;
        !ready: bool = TRUE;
        event pulse;
        on pulse { total += <count'exp>; };
        get_total(): uint is { return total; };
        when ready {
            !detail: uint = <count'exp>;
            !deep: bool = TRUE;
            when deep {
                !last_value: uint = <count'exp>;
            };
        };
    };
};

template extend packet_s of (<item'type>, <n'exp>: uint) {
    when alpha'mode {
        !added: uint = <n'exp>;
        on pulse { added += 1; };
    };
};

extend sys {
    one: packet_s of (uint, 4);
    two: alpha ready deep packet_s of (uint, 7);
    run() is also {
        emit one.pulse;
        emit two.pulse;
        out(one.alpha'data, " ", one.alpha'get_total(), " ", one.alpha'added, " ", one.alpha'ready'detail, "\n");
        out(two.data, " ", two.get_total(), " ", two.added, " ", two.last_value, "\n");
        one.mode = beta;
        one.mode = alpha;
        emit one.pulse;
        out(one.alpha'get_total(), " ", one.alpha'added, " ", two.get_total(), "\n");
    };
};
