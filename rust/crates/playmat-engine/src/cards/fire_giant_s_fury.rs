//! Fire Giant's Fury: "Whenever it deals combat damage to a player this turn, exile that many cards from the top of
//! your library. Until the end of your next turn, you may play those cards."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("FireGiantsFury.FireGiantsFuryEffect", apply),
    Handler::predicate("FireGiantsFury.IsThatGiant", is_that_giant),
];

/// Creates an end-of-turn delayed trigger watching for combat damage to any player dealt by the targeted Giant
/// (`MageObjectReference` checked via `IsThatGiant` against the delayed trigger's saved target and zone-change count).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(o) = cx.obj(0) else { return Some(()) };
    if game.obj(o).zone != Zone::Battlefield {
        return Some(());
    }
    let Ok(effect) = serde_json::from_value::<EffectDef>(serde_json::json!({
        "class": "CreateDelayedTriggerEffect",
        "end_of_turn": true,
        "ability": {
            "class": "TriggeredAbility",
            "on": {
                "e": "combat_damage_to_player_all",
                "filter": [{"p": "card", "handler": "FireGiantsFury.IsThatGiant"}]
            },
            "effects": [{
                "class": "ExileTopXMayPlayUntilEffect",
                "amount": {"v": "x"},
                "duration": "UntilEndOfYourNextTurn"
            }],
            "optional": false,
            "rule": "Whenever it deals combat damage to a player this turn, exile that many cards from the top of your library. Until the end of your next turn, you may play those cards"
        }
    })) else {
        return Some(());
    };
    cx.run(game, d, &[effect]);
    Some(())
}

/// Checks at damage time that `id` is the exact `(ObjId, zcc)` permanent saved by `src`'s delayed trigger entry.
fn is_that_giant(game: &Game, _you: Seat, src: Option<ObjId>, id: ObjId) -> bool {
    let Some(holder) = src else { return false };
    let Some(dt) = game.delayed_triggers.iter().find(|d| d.holder == holder) else { return false };
    let Some(Target::Obj(target)) = dt.targets.first().and_then(|ts| ts.first().copied()) else {
        return false;
    };
    let Some(zcc) = dt.target_zcc.first().and_then(|zs| zs.first().copied()) else {
        return false;
    };
    id == target && game.obj(id).zone == Zone::Battlefield && game.obj(id).zcc == zcc
}
