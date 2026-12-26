-- HDL-03: ports carry packed vectors. A signal with an X/Z bit or more
-- than 32 bits reads as an MVL vector, and an MVL vector can be written.
-- The injected twin in tests/hdl_profile.rs prints the same output.
unit vector_u {
    unk: in simple_port of uint(bits:4) is instance;
    keep unk.hdl_path() == "profile.unknown_bits";
    wide: inout simple_port of uint(bits:64) is instance;
    keep wide.hdl_path() == "profile.wide";
};
extend sys {
    v: vector_u is instance;
    run() is also {
        hdl_load("PROFILE_DESIGN", "profile");
        hdl_run(1);
        out(v.unk$, "\n");
        out(v.wide$, "\n");
        v.wide$ = 64'h0000_00xz_0000_ffff;
        out(v.wide$, "\n");
    };
};
