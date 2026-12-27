-- HDL-03: integers written to ports and 'path' signals reach signals wider
-- than 32 bits, and unsigned 32-bit values above 0x7fff_ffff reach a 32-bit
-- signal. The injected twin in tests/hdl_profile.rs prints the same output.
unit writer_u {
    word: inout simple_port of uint is instance;
    keep word.hdl_path() == "port_write.word";
    wide: inout simple_port of uint(bits:64) is instance;
    keep wide.hdl_path() == "port_write.wide";
    offset: inout simple_port of int(bits:40) is instance;
    keep offset.hdl_path() == "port_write.offset";
};
extend sys {
    w: writer_u is instance;
    run() is also {
        hdl_load("PROFILE_DESIGN", "port_write");
        hdl_run(1);
        w.word$ = 32'h8000_0000;
        out(w.word$, "\n");
        w.word$ = 32'hffff_ffff;
        out(w.word$, "\n");
        out(hdl_get("port_write.word"), "\n");
        w.wide$ = 64'h1;
        out(w.wide$, "\n");
        w.wide$ = 64'hffff_ffff_ffff_fffe;
        out(w.wide$, "\n");
        w.offset$ = -2;
        out(w.offset$, "\n");
        'port_write.wide' = 5;
        out('port_write.wide', "\n");
    };
};
