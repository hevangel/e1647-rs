extend sys {
    run() is also {
        hdl_load("PROFILE_DESIGN", "profile");
        hdl_run(1);
        out(hdl_get("profile.unknown_bits"), "\n");
        hdl_set("profile.unknown_bits", 4'bzx10);
        out(hdl_get("profile.unknown_bits"), "\n");
        hdl_finish();
    };
};
