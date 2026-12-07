struct item_s {
    value: uint(bits: 3);
    keep value < 7;
};
sequence seq_s using item = item_s, created_driver = driver_u;
extend driver_u { !observed: uint; };
extend seq_s {
    !trans: item_s;
    body() is also {
        trans = new item_s;
        do trans keeping { keep value >= 7; value <= 7 };
        driver.observed = trans.value;
    };
};
extend sys {
    !driver: driver_u;
    run() is also { out(driver.observed, "\n"); };
};
