template struct monitor_s of (<number'exp>: uint) {
    assume true(<number'exp> == 3) else { out("base ", <number'exp>, "\n"); };
};
template extend monitor_s of (<number'exp>: uint) {
    expect true(<number'exp> == 4) else { out("extension ", <number'exp>, "\n"); };
};
extend sys {
    !monitor: monitor_s of (3);
    run() is also { wait [2]*cycle; };
};
