extend sys {
    event pulse;
    event release_gate;
    !done: bool = FALSE;
    !synced: bool = FALSE;
    !valid: bool = FALSE;
    !noise: bool = TRUE;
    expect eventually ({true(valid); true(valid)} @pulse)
        else dut_error("clocked rule missed its samples");
    expect (not true(noise)) @pulse
        else dut_error("clocked invariant read an idle cycle");

    clocked_wait() @sys.any is {
        wait [2]*cycle @pulse;
        done = TRUE;
        sync cycle @release_gate;
        synced = TRUE;
    };

    run() is also {
        start clocked_wait();
        wait [2]*cycle;
        check that not done;
        valid = TRUE;
        noise = FALSE;
        emit pulse;
        wait [1]*cycle;
        valid = FALSE;
        noise = TRUE;
        wait [2]*cycle;
        check that not done;
        valid = TRUE;
        noise = FALSE;
        emit pulse;
        wait [2]*cycle;
        check that done;
        check that not synced;
        emit release_gate;
        wait [2]*cycle;
        check that synced;
        out("explicit clock passed\n");
    };
};
