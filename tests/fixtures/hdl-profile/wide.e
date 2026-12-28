extend sys {
    run() is also {
        hdl_load("PROFILE_DESIGN", "profile");
        hdl_run(1);
        hdl_set("profile.wide", 64'h1_0000_0001);
        out(hdl_get("profile.wide"), "\n");
        hdl_finish();
    };
};
