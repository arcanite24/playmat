//! Taunt from the Rampart: "Goad all creatures your opponents control. Until your next turn, those creatures can't
//! block."

use super::*;
use crate::state::ResolvedStatic;

const CANT_BLOCK: &str = "TauntFromTheRampart.CantBlockEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("TauntFromTheRampart.TauntFromTheRampartEffect", apply),
    Handler::restriction(CANT_BLOCK, cant_block_applies, &[Restrict::CantBlock(always_true)]),
];

/// Goads every creature opponents currently control and prevents those creatures from blocking until your next turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let creatures: Vec<(ObjId, u32)> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| game.obj(id).controller != you && game.has_type(id, CardType::Creature))
        .map(|id| (id, game.obj(id).zcc))
        .collect();
    let mut targets: Vec<(Target, u32)> = Vec::with_capacity(creatures.len());
    for (id, zcc) in creatures {
        game.goaded.push((id, zcc, you));
        targets.push((Target::Obj(id), zcc));
    }
    if !targets.is_empty() {
        let effect: EffectDef =
            serde_json::from_value(serde_json::json!({"class": "CardStatic", "handler": CANT_BLOCK})).ok()?;
        let ts = game.timestamp();
        game.card_statics.push(ResolvedStatic {
            effect,
            source: cx.source_id(),
            controller: you,
            timestamp: ts,
            targets,
            until_turn_of: Some(you),
            lasting: false,
        });
    }
    Some(())
}

fn cant_block_applies(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(id).zone == Zone::Battlefield
        && cx
            .targets
            .iter()
            .any(|(t, zcc)| matches!(t, Target::Obj(o) if *o == id && game.obj(*o).zcc == *zcc))
}

fn always_true(_game: &Game, _cx: &StaticCx, _blocker: ObjId, _attacker: ObjId) -> bool {
    true
}
