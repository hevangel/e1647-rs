-- A vector compares with an integer as an unsigned value, at any width.
extend sys {
    run() is also {
        var n: int = 5;
        var m: int = -1;
        out(8'b00000h0h == n, " ", 4'bh0h == n, " ", 4'bh0h != n, " ", 4'bhhhh > m, "\n");
        out(4'bhx0h == n);
    };
};
