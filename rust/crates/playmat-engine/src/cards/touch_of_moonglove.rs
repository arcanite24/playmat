//! Touch of Moonglove: "Target creature you control gets +1/+0 and gains deathtouch until end of turn. Whenever a
//! creature dealt damage by that creature this turn dies, its controller loses 2 life."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("TouchOfMoonglove.TouchOfMoongloveAddTriggerEffect", apply),
    Handler::effect("TouchOfMoonglove.TouchOfMoongloveLoseLifeEffect", lose_life_effect),
    Handler::trigger(
        "TouchOfMoonglove.TouchOfMoongloveDelayedTriggeredAbility",
        "new DiesCreatureTriggeredAbility(new LoseLifeTargetEffect(2), false)",
        dealt_by_creature,
    ),
];

/// Registers the end-of-turn delayed trigger tracking the targeted creature.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(creature) = cx.obj(0) else { return Some(()) };
    if game.obj(creature).zone != Zone::Battlefield {
        return Some(());
    }
    let Ok(effect) = serde_json::from_value::<EffectDef>(serde_json::json!({
        "class": "CreateDelayedTriggerEffect",
        "end_of_turn": true,
        "ability": {
            "class": "TriggeredAbility",
            "on": {
                "e": "dies_all",
                "filter": [{"p": "type", "t": "CREATURE"}],
                "include_self": true
            },
            "check": "TouchOfMoonglove.TouchOfMoongloveDelayedTriggeredAbility",
            "effects": [
                {
                    "class": "CardEffect",
                    "handler": "TouchOfMoonglove.TouchOfMoongloveLoseLifeEffect"
                }
            ],
            "optional": false,
            "rule": "Whenever a creature dealt damage by that creature this turn dies, its controller loses 2 life."
        }
    })) else {
        return Some(());
    };
    cx.run(game, d, &[effect]);
    Some(())
}

/// Causes the controller of the dying creature to lose 2 life.
fn lose_life_effect(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some((_, died_controller)) = cx.item.died else { return Some(()) };
    lose_life(game, died_controller, 2);
    Some(())
}

/// Matches when the dying creature was dealt damage this turn by the creature targeted by Touch of Moonglove.
/// Java checks this only in `checkTrigger`, so it holds once the trigger is resolving.
fn dealt_by_creature(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| {
        item.from_delayed.is_some()
            && r.from_delayed == item.from_delayed
            && r.card == item.card
            && r.ability == item.ability
    }) {
        return true;
    }
    let Some(holder) = item.from_delayed else { return false };
    let Some(dt) = game.delayed_triggers.iter().find(|dt| dt.holder == holder) else { return false };
    let Some(Target::Obj(attacker)) = dt.targets.first().and_then(|ts| ts.first().copied()) else {
        return false;
    };
    let Some((died, _)) = item.died else { return false };
    let zcc = game.obj(died).zcc;
    game.damaged_by_source.iter().any(|&(s, o, z)| s == attacker && o == died && (z == zcc || z + 1 == zcc))
}
