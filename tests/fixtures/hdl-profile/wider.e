// HDL-09: a signal wider than 256 bits is refused and the session goes on.
extend sys {
    run() is also {
        hdl_load("PROFILE_DESIGN", "wider_profile");
        hdl_run(1);
        out(hdl_get("wider_profile.huge_bus"));
    };
    check() is also {
        out("narrow ", hdl_get("wider_profile.narrow"), "\n");
        hdl_finish();
    };
};
