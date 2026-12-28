struct packet {
    event done;
    kind: bool;
    cover done is { item kind; };
    fire() is { emit done; };
};
unit agent_u {
    !p: packet;
    send(k: bool) is {
        p = new;
        p.kind = k;
        p.fire();
    };
};
extend sys {
    tx: agent_u is instance;
    rx: agent_u is instance;
    setup() is also {
        set_config(cover, mode, normal);
        covers.set_per_inst_for_struct("packet", "agent_u");
    };
    run() is also {
        covers.set_unicov_hier(tx, "top.tx_agent");
        covers.set_cross_instance_collection("packet.done.kind", "...", TRUE);
        tx.send(TRUE);
        rx.send(FALSE);
        rx.send(FALSE);
        out(covers.get_top_size_items(1), "\n");
    };
};
