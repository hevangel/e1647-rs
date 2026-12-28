<'
struct s {
    event tick;
};
extend sys {
    s1: s;
    event go is @nosuch_trigger;
    event done;
    on nosuch_on { out("x"); };
    expect @nosuch_expect => @done;
    t() @sys.nosuch_clock is {
        wait @nosuch_wait;
        sync @s1.nosuch_member;
        emit nosuch_emit;
    };
};
'>
