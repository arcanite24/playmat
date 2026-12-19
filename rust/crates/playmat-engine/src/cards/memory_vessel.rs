//! Memory Vessel: "{T}, Exile Memory Vessel: Each player exiles the top seven cards of their library. Until your next
//! turn, players may play cards they exiled this way, and they can't play cards from their hand. Activate only as a
//! sorcery."

use super::*;

const PLAY_HANDLER: &str = "MemoryVessel.MemoryVesselPlayEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("MemoryVessel.MemoryVesselExileEffect", exile_and_allow),
    Handler::as_though("MemoryVessel.MemoryVesselPlayEffect", AsThough::Play(play_exiled))
        .on_start(point)
        .until_your_next_turn(),
    Handler::rule(
        "MemoryVessel.MemoryVesselPreventionEffect",
        Rule::Several(&[Rule::CantCast(cant_cast_hand), Rule::CantPlayLandsFromHand(always)]),
    )
    .until_your_next_turn(),
];

/// Each player exiles the top seven cards of their library. Until the controller's next turn, each player may play
/// the cards they exiled this way.
fn exile_and_allow(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut exiled = Vec::new();
    for k in 0..game.seats() {
        let p = (you + k) % game.seats();
        if game.player(p).lost {
            continue;
        }
        let top: Vec<ObjId> = game.player(p).library.iter().take(7).copied().collect();
        for c in top {
            game.move_to(c, Zone::Exile);
            if game.obj(c).zone == Zone::Exile {
                exiled.push(Target::Obj(c));
            }
        }
    }
    if exiled.is_empty() {
        return Some(());
    }
    let handler = serde_json::from_value(serde_json::json!(PLAY_HANDLER)).ok()?;
    cx.run_on(
        game,
        d,
        &[EffectDef::CardStatic {
            handler,
            args: Vec::new(),
            effects: Vec::new(),
            filters: Vec::new(),
            abilities: Vec::new(),
        }],
        exiled,
    );
    Some(())
}

/// Records every exiled card with its post-exile zone-change count.
fn point(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    Some(
        cx.targets
            .iter()
            .filter_map(|(t, _)| match t {
                Target::Obj(o) => Some((Target::Obj(*o), game.obj(*o).zcc)),
                Target::Player(_) => None,
            })
            .collect(),
    )
}

/// `PLAY_FROM_NOT_OWN_HAND_ZONE`: each player may play the cards they exiled this way until your next turn.
fn play_exiled(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, _: &CardDef) -> Option<PlayWay> {
    if game.obj(id).zone != Zone::Exile || game.obj(id).owner != seat {
        return None;
    }
    let zcc = game.obj(id).zcc;
    cx.targets.contains(&(Target::Obj(id), zcc)).then(PlayWay::default)
}

/// `CAST_SPELL` from hand is prevented for all players until your next turn.
fn cant_cast_hand(game: &Game, _: &StaticCx, _: Seat, id: ObjId, _: &CardDef) -> bool {
    game.obj(id).zone == Zone::Hand
}

/// `PLAY_LAND` from hand is prevented for all players until your next turn.
fn always(_: &Game, _: &StaticCx, _: Seat) -> bool {
    true
}
