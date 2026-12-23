unit n_u {
    event e1;
    event e2;
    !seq: uint = 0;
    !both: uint = 0;
    !only1: uint = 0;
    w_seq() @sys.any is { wait {@e1; @e2}; seq = seq + 1; };
    w_and() @sys.any is { wait @e1 and @e2; both = both + 1; };
    w_not() @sys.any is { wait @e1 and not @e2; only1 = only1 + 1; };
};
extend sys {
    a: n_u is instance;
    b: n_u is instance;
    run() is also {
        start a.w_seq(); start b.w_seq();
        start a.w_and(); start b.w_and();
        start a.w_not(); start b.w_not();
        sync;
        emit a.e1; emit b.e2;
        sync;
        emit a.e1;
        sync;
        emit a.e2;
        sync;
        emit a.e1; emit a.e2;
        sync;
        out("a seq ", a.seq, " both ", a.both, " only1 ", a.only1, "; b seq ", b.seq, " both ", b.both, " only1 ", b.only1);
        emit b.e1;
        sync;
        emit b.e2;
        sync;
        emit b.e1; emit b.e2;
        sync;
        out("a seq ", a.seq, " both ", a.both, " only1 ", a.only1, "; b seq ", b.seq, " both ", b.both, " only1 ", b.only1);
    };
};
