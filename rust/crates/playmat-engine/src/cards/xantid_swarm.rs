//! Xantid Swarm: "Whenever Xantid Swarm attacks, defending player can't cast spells this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "XantidSwarm.XantidSwarmTriggeredAbility",
        "new AttacksTriggeredAbility($0, false)",
        any_batch,
    ),
    Handler::rule("XantidSwarm.XantidSwarmReplacementEffect", Rule::CantCast(cant_cast))
        .on_start(snapshot_defender),
];

fn snapshot_defender(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let defender = game.obj(cx.source).attacking.or_else(|| {
        let src_zcc = game.obj(cx.source).zcc;
        game.watch
            .attacked_players
            .iter()
            .rev()
            .find(|(id, zcc, _)| *id == cx.source && *zcc == src_zcc)
            .map(|&(_, _, seat)| seat)
    });
    match defender {
        Some(p) => Some(vec![(Target::Player(p), 0)]),
        None => Some(Vec::new()),
    }
}

fn cant_cast(_game: &Game, cx: &StaticCx, seat: Seat, _id: ObjId, _face: &CardDef) -> bool {
    cx.target_player(0) == Some(seat)
}
