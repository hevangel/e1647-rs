struct record_s {
    !rank: uint;
};

extend sys {
    run() is also {
        var records: list of record_s;
        var numbers: list of int = {1; 2; 3};
        var rows: list of list of int = {{1}; {2}};
        var real_indices: list of real = {0.0; 1.0};
        var top: bool = numbers.top();
        var head: bool = numbers.top0();
        var popped: string = numbers.pop();
        var first_popped: string = numbers.pop0();
        var copied: list of string = numbers.copy();
        var reversed: string = numbers.reverse().top();
        var present: string = numbers.exists(0);
        numbers.exists(0.5);
        numbers.delete(FALSE);
        numbers.fast_delete("one");
        numbers.add("one");
        numbers.push0({TRUE; FALSE});
        rows.add({TRUE});
        numbers.insert("zero", TRUE);
        numbers.is_a_permutation(0);
        var equals: int = numbers.is_a_permutation({1; 2; 3});
        var cleared: int = numbers.clear();
        numbers.get_indices(real_indices);
        records.sort_by_field(1);
        records.sort_by_field();
    };
};
