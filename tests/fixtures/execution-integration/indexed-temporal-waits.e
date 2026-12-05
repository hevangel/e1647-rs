struct agent_s {
    event done;
};
extend sys {
    !agents: list of agent_s;
    !finished: bool = FALSE;
    listener() @sys.any is {
        var slot: uint = 0;
        wait @agents[slot].done;
        finished = TRUE;
    };
    run() is also {
        agents = {new agent_s; new agent_s};
        start listener();
        wait [2]*cycle;
        emit agents[1].done;
        wait [2]*cycle;
        out(finished, " ");
        emit agents[0].done;
        wait [2]*cycle;
        out(finished, "\n");
    };
};
