type row_t: list of uint;
type grid_t: list of row_t;
struct item_s {
    !value: uint;
    build(other: item_s): uint is { return value + other.value; };
};
extend sys {
    run() is also {
        var grid: grid_t = {{1}};
        var row: row_t = {2; 3};
        var more: grid_t = {{4}; {5}};
        grid.add(row);
        grid.add0(more);
        grid.insert(2, row);
        grid.insert(grid.size(), more);
        out(grid, " ", grid.flatten(), "\n");
        var objects: list of item_s = {new item_s with { value = 3; }};
        out(objects.top().build(new with { value = 4; }), "\n");
    };
};
