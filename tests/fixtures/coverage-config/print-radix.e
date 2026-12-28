extend sys {
    !n: int = -26;
    run() is also {
        var l: list of uint = {5; 10};
        print n;
        set_config(print, radix, hex);
        print n, l;
        out(n, "\n");
        set_config(print, radix, bin);
        print 5;
        set_config(print, radix, dec);
        print n;
    };
};
