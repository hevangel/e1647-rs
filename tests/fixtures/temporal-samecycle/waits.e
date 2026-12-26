extend sys {
    a: event;
    once() @sys.any is {
        wait [2]*@a;
        out("two occurrences matched\n");
    };
    counted() @sys.any is {
        wait [2]*cycle;
        out("two cycles passed\n");
    };
    drive() @sys.any is {
        wait [1]*cycle;
        emit a;
        emit a;
        out("emitted twice\n");
        wait [3]*cycle;
    };
    run() is also {
        start once();
        start counted();
        start drive();
    };
};
