//! Long River Lurker: "When Long River Lurker enters, target creature you control can't be blocked this turn. Whenever
//! that creature deals combat damage this turn, you may exile it. If you do, return it to the battlefield under its
//! owner's control."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("LongRiverLurker.LongRiverLurkerEffect", apply),
    Handler::predicate("LongRiverLurker.LongRiverLurkerIsThatCreature", is_that_creature),
];

/// Creates an end-of-turn delayed trigger watching for combat damage dealt by the targeted creature
/// (`DAMAGED_BATCH_BY_SOURCE` with `isCombatDamage()` and `MageObjectReference`).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(o) = cx.obj(0) else { return Some(()) };
    if game.obj(o).zone != Zone::Battlefield {
        return Some(());
    }
    let effect: EffectDef = serde_json::from_value(serde_json::json!({
        "class": "CreateDelayedTriggerEffect",
        "end_of_turn": true,
        "ability": {
            "class": "TriggeredAbility",
            "on": {
                "e": "deals_damage",
                "filter": [{"p": "card", "handler": "LongRiverLurker.LongRiverLurkerIsThatCreature"}],
                "only_combat": true
            },
            "effects": [{"class": "ExileThenReturnTargetEffect"}],
            "optional": true,
            "rule": "Whenever that creature deals combat damage this turn, you may exile it. If you do, return it to the battlefield under its owner's control."
        }
    }))
    .ok()?;
    cx.run(game, d, &[effect]);
    Some(())
}

/// Checks at damage time that `id` is the exact `(ObjId, zcc)` permanent saved by `src`'s delayed trigger entry.
fn is_that_creature(game: &Game, _you: Seat, src: Option<ObjId>, id: ObjId) -> bool {
    let Some(holder) = src else { return false };
    let Some(dt) = game.delayed_triggers.iter().find(|d| d.holder == holder) else { return false };
    let Some(Target::Obj(target)) = dt.targets.first().and_then(|t| t.first()).copied() else {
        return false;
    };
    let Some(zcc) = dt.target_zcc.first().and_then(|z| z.first()).copied() else { return false };
    id == target && game.obj(id).zone == Zone::Battlefield && game.obj(id).zcc == zcc
}
