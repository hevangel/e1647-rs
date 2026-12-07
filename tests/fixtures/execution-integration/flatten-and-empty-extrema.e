type row_t: list (key: it) of int;
type grid_t: list of row_t;
struct point_s {
    !measure: uint;
};
extend sys {
    run() is also {
        var grid: grid_t = {{2; 7}; {}; {3}};
        var flat: list of int = grid.flatten();
        out(grid, " ", flat, "\n");
        flat[0] = 99;
        out(grid[0][0], " ", flat[0], "\n");
        var cube: list of list of list of int = {{{1}; {2; 3}}; {{4}}};
        out(cube.flatten(), "\n");
        var no_rows: grid_t;
        var one_row: row_t = {9};
        var copied := one_row.flatten();
        out(no_rows.flatten(), " ", copied, " ", copied list_ptr== one_row, "\n");

        var signed_items: list of int;
        var unsigned_items: list of uint;
        var points: list of point_s;
        out(signed_items.min_value(), " ", signed_items.max_value(it), "\n");
        out(unsigned_items.min_value(it + 1), " ", unsigned_items.max_value(), "\n");
        out(points.min_value(it.measure), " ", points.max_value(it.measure.as_a(int)), "\n");
        signed_items.add(-4);
        signed_items.add(6);
        out(signed_items.min_value(), " ", signed_items.max_value(), "\n");
    };
};
