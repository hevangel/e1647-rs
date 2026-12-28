extend sys {
    run() is also {
        hdl_load("PROFILE_DESIGN", "profile");
        hdl_set("profile.word", 4294967296);
    };
};
