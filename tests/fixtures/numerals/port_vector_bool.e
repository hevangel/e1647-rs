-- A bool port takes no vector (E0429).
unit flag_u {
    p: out simple_port of bool is instance;
};
extend sys {
    f: flag_u is instance;
    run() is also {
        f.p$ = 2'b1x;
        out("not reached\n");
    };
};
