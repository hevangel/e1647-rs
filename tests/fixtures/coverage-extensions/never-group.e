-- `never` is not a group option either; the group-level rejection stops
-- the remaining option checks of that group.
extend sys {
    event cg;
    !n: int = 0;
    cover cg using never = TRUE is {
        item n: int using ranges = { range([0..1], "", 1); };
    };
};
