<'
extend sys {
    event d;
    run() is also {
        emit d;
        // `d` never occurs again, so this `cycle` of `d` cannot close.
        wait {cycle} @d;
        out("not reached\n");
    };
};
'>
