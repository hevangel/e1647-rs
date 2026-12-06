struct entry_s {
    !rank: int;
    combine(other: entry_s): int is { return rank + other.rank; };
};
extend sys {
    run() is also {
        var entries: list of entry_s = {new entry_s with { rank = 2; }};
        entries.push0(new entry_s with { rank = 1; });
        var last_rank := entries.copy().top().combine(new with { rank = 10; });
        var first_rank := entries.reverse().top().rank;
        var via_index := entries.get_indices({0}).top().combine(new with { rank = 20; });

        var numbers: list of int = {1; 2};
        numbers.push({3; 4});
        numbers.insert(0, -1);
        numbers.delete(1);
        numbers.fast_delete(1);
        var present := numbers.exists(1);
        var selected := numbers.get_indices({1; 0});
        var same := selected.is_a_permutation({-1; 4});
        var last_item := selected.pop();
        var first_item := selected.pop0();
        selected.clear();

        var rows: list of list of int = {{1}; {2}};
        var row: list of int = {5; 6};
        var more: list of list of int = {{7}; {8}};
        rows.add0(row);
        rows.insert(rows.size(), more);

        out(last_rank, " ", first_rank, " ", via_index, " ", present, " ", same, " ", first_item, " ", last_item, "\n");
        out(numbers, " ", selected, " ", rows, "\n");
    };
};
