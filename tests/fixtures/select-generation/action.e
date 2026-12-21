type color_t: [RED, GREEN, BLUE];
extend sys {
    run() is also {
        var factor: uint = 3;
        var value: uint = select { 1 : 5; };
        var ranged := select { 1 : [3 .. 4]; 0 : 9; };
        var centered := select { 1 : normal(100, 0); };
        var weighted := select { factor : 1; 0 : 2; };
        var color: color_t = select { 1 : GREEN; };
        var computed := select { 1 : factor * 2; };
        print value, ranged in [3 .. 4], centered, weighted, color, computed;
    };
};
