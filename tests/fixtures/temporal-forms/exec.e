<'
unit mon_u {
    event req;
    event ack;
    !served: uint;
    -- The blocks run at each success of their operand: every `req`, every
    -- `ack` that follows one, and the whole rule's right side.
    expect @req exec { out("req seen"); } =>
        {[..]*cycle; @ack exec { served += 1; out("ack ", served); }}
        else dut_error("unanswered");
};
extend sys {
    mon: mon_u is instance;
    event a;
    event b;
    waiter() @any is {
        var n: uint = 0;
        -- A sequence item's block runs only where the sequence reaches it,
        -- so the `b` before the first `a` is not counted.
        wait {@a exec { out("a"); }; [..]*cycle; @b exec { n += 1; out("b after a ", n); }}
            exec { out("whole"); };
        out("waiter resumed with ", n);
    };
    run() is also {
        start waiter();
        wait cycle;
        emit b;
        wait cycle;
        emit a;
        emit mon.ack;
        wait cycle;
        emit mon.req;
        wait cycle;
        emit b;
        emit mon.ack;
        wait [3]*cycle;
    };
};
'>
