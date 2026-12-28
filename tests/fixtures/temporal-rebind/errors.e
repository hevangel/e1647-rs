<'
struct chan_s {
    event go;
};
extend sys {
    !chans: list of chan_s;
    !idx: uint;
    expect @chans[idx].go => eventually @chans[idx].go else dut_error("unused");
    pre_generate() is also {
        chans.add(new chan_s);
    };
    run() is also {
        wait cycle;
        -- New attempts cannot bind: reported once, the old binding stays.
        idx = 3;
        wait [3]*cycle;
        emit chans[0].go;
        wait cycle;
    };
};
'>
