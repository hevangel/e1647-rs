extend sys {
    !position: real = -4.25;
    !unchanged: real = 2.25;
    expect eventually rise(position) else { out("missing rise\n"); };
    expect eventually fall(position) else { out("missing fall\n"); };
    expect eventually change(position) else { out("missing change\n"); };
    expect not change(unchanged) else { out("unexpected change\n"); };
    run() is also {
        wait [1]*cycle;
        position = -3.75;
        wait [1]*cycle;
        position = -4.5;
        wait [1]*cycle;
        out("real edges passed\n");
    };
};
