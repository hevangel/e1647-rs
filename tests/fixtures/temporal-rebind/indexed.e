<'
struct chan_s {
    event go;
    event done;
};
struct bank_s {
    !chans: list of chan_s;
};
extend sys {
    !chans: list of chan_s;
    !bank: bank_s;
    static !shared: list of chan_s;
    !idx: uint;
    expect @chans[idx].go => {@chans[idx].done} else dut_error("indexed rule");
    pre_generate() is also {
        chans.add(new chan_s);
        chans.add(new chan_s);
        bank = new bank_s;
        bank.chans.add(new chan_s);
    };
    -- A TCM sampling event may index a list; it binds when the body starts.
    clocked() @chans[1].go is {
        wait @bank.chans[0].go;
        out("clocked saw the nested receiver");
    };
    -- A wait binds when it starts: moving `idx` does not move it.
    pinned() @sys.any is {
        wait @chans[idx].done;
        out("pinned saw channel 0 with idx ", idx);
    };
    sampled() @sys.any is {
        wait @bank.chans[0].go @chans[idx].go;
        out("sampled on an indexed clock");
    };
    held() @sys.any is {
        wait @sys::shared[0].go;
        out("static list holder");
    };
    run() is also {
        sys::shared.add(new chan_s);
        start held();
        start pinned();
        start sampled();
        start clocked();
        wait cycle;
        emit chans[0].go;
        emit bank.chans[0].go;
        emit chans[1].go;
        emit sys::shared[0].go;
        wait cycle;
        emit chans[0].done;
        wait cycle;
        idx = 1;
        emit chans[1].go;
        emit bank.chans[0].go;
        wait cycle;
        emit chans[1].done;
        wait cycle;
        -- Channel 0 is no longer watched.
        emit chans[0].go;
        wait [2]*cycle;
    };
};
'>
