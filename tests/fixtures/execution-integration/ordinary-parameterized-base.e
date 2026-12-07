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

struct child_s like parent_s of (uint, 5) {
    !label_value: uint = 4;
};

struct leaf_s like child_s {
    result_value(): uint is { return payload + label_value; };
};

template unit base_u of (<t'type>, <n'exp>: uint = 7) {
    !reading: uint = <n'exp>;
};
unit child_u like base_u of (uint) {};
template unit middle_u of (<t'type>) like child_u {};
unit leaf_u like middle_u of (uint) {};
unit final_u like leaf_u {};
extend any_unit {
    !hook_value: uint = 11;
};

extend sys {
    first_item: leaf_s;
    second_item: parent_s of (uint, 8);
    fixed_unit: final_u is instance;
    run() is also {
        emit first_item.pulse;
        emit second_item.pulse;
        out(first_item.result_value(), " ", first_item.alpha'seen, " ", first_item.alpha'bonus, "\n");
        out(second_item.payload, " ", second_item.alpha'seen, "\n");
        out(fixed_unit.reading, " ", fixed_unit.hook_value, "\n");
    };
};
