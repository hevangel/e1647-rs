-- GEN-05: later soft constraints have higher priority, and generation keeps
-- the compatible soft subset that is greatest by priority instead of
-- dropping every soft constraint at once.
struct order_s {
    code: uint(bits: 4);
    keep soft code == 4;
    keep soft code == 9;
};
extend order_s {
    keep soft code == 11;
};
struct subset_s {
    code: uint(bits: 4);
    other: uint(bits: 4);
    keep code < 8;
    keep soft other == 6;
    keep soft code == 12;
};
struct groups_s {
    a: uint(bits: 4);
    b: uint(bits: 4);
    keep soft a == 1;
    keep soft b == 2;
    keep soft a + b == 10;
};
struct tail_s {
    code: uint(bits: 4);
    keep code > 10;
    keep soft code >= 11;
    keep soft code <= 12;
    keep soft code != 11;
    keep soft code == 1;
    keep soft code == 2;
    keep soft code == 3;
    keep soft code == 4;
};
type mode_t: [alpha, beta];
type size_t: [small, large];
struct joint_s {
    !mode: mode_t = alpha;
    !size: size_t = large;
    shared: uint(bits: 4);
    keep soft shared == 3;
    keep soft shared == 4;
    when alpha'mode {
        a: uint(bits: 4);
        keep a == shared + 1;
        keep soft a == 9;
    };
    when large'size {
        keep shared != 4;
    };
};
struct option_s {
    code: uint;
};
struct chooser_s {
    !choices: list of option_s;
    target: option_s;
    keep target chosen_from read_only(choices);
    keep target.code >= 3;
    keep soft target.code == 5;
    keep soft target.code == 2;
};
extend sys {
    !chooser: chooser_s;
    run() is also {
        var order: order_s;
        var subset: subset_s;
        var groups: groups_s;
        var tail: tail_s;
        var joint: joint_s;
        gen order;
        gen subset;
        gen groups;
        gen tail;
        gen joint;
        print order.code, subset.code < 8, subset.other, groups.a, groups.b, tail.code;
        print joint.shared, joint.alpha'a;
        for each (code) in {2; 3; 5; 7} {
            var candidate: option_s = new;
            candidate.code = code;
            chooser.choices.push(candidate);
        };
        gen chooser.target;
        print chooser.target.code;
    };
};
