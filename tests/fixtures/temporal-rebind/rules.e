<'
unit port_u {
    event req;
    event ack;
    event ask;
    event reply;
    event bad;
    event seen;
};
extend sys {
    a: port_u is instance;
    b: port_u is instance;
    !cur: port_u;
    -- An attempt keeps the port it started on: the request on `a` is
    -- answered by `a` although `cur` is `b` by then.
    expect @cur.req => {[1]*cycle; @cur.ack} else dut_error("old attempt moved");
    -- New attempts use the new port: the question on `b` is never
    -- replied to, and the reply on `a` does not count.
    expect @cur.ask => eventually @cur.reply else dut_error("new attempt follows cur");
    -- An invariant watches the port in effect at each attempt: only the
    -- second `bad` below is on that port.
    expect not @cur.bad else dut_error("bad on the current port");
    -- A rule that only has to succeed once is satisfied by any binding.
    expect @cur.seen else dut_error("never seen");
    run() is also {
        cur = a;
        emit a.seen;
        emit a.req;
        wait cycle;
        cur = b;
        wait cycle;
        emit a.ack;
        emit b.ask;
        wait cycle;
        emit a.reply;
        emit a.bad;
        wait cycle;
        emit b.bad;
        wait cycle;
        out("done");
    };
};
'>
