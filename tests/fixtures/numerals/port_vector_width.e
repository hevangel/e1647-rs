-- A vector written to a port with an explicit width must have that width
-- (HDL-03, E0800).
unit wide_u {
    p: out simple_port of uint(bits:8) is instance;
};
extend sys {
    w: wide_u is instance;
    run() is also {
        w.p$ = 4'b1x01;
        out("not reached\n");
    };
};
