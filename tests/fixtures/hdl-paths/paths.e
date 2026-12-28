extend sys {
    run() is also {
        var a := 'top.bus[3].data';
        var b := 'top.bus[7:0]';
        var c := 'top.bus[3][4]';
        var d := 'top.dut.\g_core[0]';
        var e := 'top.\escaped.name';
        var f := '\escaped';
        var g := 'hFF\suffix';
        var h := 'hFF[3]';
        var i := 'hFF.bus.data';
        var j := 'hFF';
        var k := 'top.123';
        'top.bus[3]' = 1;
    };
};
