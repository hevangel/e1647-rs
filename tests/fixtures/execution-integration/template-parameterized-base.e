type mode_t: [alpha, beta];

template struct parent_s of (<t'type>, <ticket'exp>: uint) {
    !mode: mode_t = alpha;
    payload: <t'type>;
    keep payload == <ticket'exp>;
    when alpha'mode {
        !seen: uint = <ticket'exp>;
        event pulse;
        on pulse { seen += <ticket'exp>; };
    };
};

template extend parent_s of (<t'type>, 5) {
    when alpha'mode {
        !bonus: uint = 20;
    };
};

template struct child_s of (<n'exp>: uint) like parent_s of (uint, (<n'exp> + 1)) {
    !label_value: uint = <n'exp>;
};

template struct leaf_s of (<n'exp>: uint) like child_s of (<n'exp>) {
    result_value(): uint is { return payload + label_value; };
};

extend sys {
    first_item: leaf_s of (4);
    second_item: leaf_s of (7);
    run() is also {
        emit first_item.pulse;
        emit second_item.pulse;
        out(first_item.result_value(), " ", first_item.alpha'seen, " ", first_item.alpha'bonus, "\n");
        out(second_item.result_value(), " ", second_item.alpha'seen, "\n");
    };
};
