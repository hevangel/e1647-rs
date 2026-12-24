extend sys {
    a: event;
    b: event;
    !count: uint;
    expect @a => {@b; delay(10)} else out("delay");
    expect @a => {@a; @b} exec { count = count + 1; } else out("exec");
    expect @a => detach({@b; @a}) else out("detach parses");
    run() is also {
        wait detach(@b);
        wait delay(5);
        wait @a exec { count = 0; };
    };
};
