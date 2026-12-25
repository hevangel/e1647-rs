-- A hexadecimal literal over 127 bits is a vector of known bits. It prints
-- and slices, but cannot be read as an integer.
extend sys {
    run() is also {
        var wide := 'h1FFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFF;
        out(wide[128:124], " ", wide == wide, "\n");
        var small: uint = wide;
    };
};
