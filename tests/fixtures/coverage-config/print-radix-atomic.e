extend sys {
    run() is also { print 255; };
    check() is also {
        set_config(print, radix, hex, radix, oct);
    };
    finalize() is also { print 255; };
};
