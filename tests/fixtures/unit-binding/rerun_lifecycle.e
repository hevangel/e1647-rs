-- rerun() is legal only during the run phase (E0420 in a generation
-- hook or the check phase) and takes no arguments (E0402).
extend sys {
    post_generate() is also { rerun(); };
    connect_pointers() is also { sys.rerun(1); };
    check() is also { rerun(); };
    run() is also { out("run\n"); };
};
