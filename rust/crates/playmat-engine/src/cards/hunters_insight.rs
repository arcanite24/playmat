//! Hunter's Insight: "Choose target creature you control. Whenever that creature deals combat damage to a player or
//! planeswalker this turn, draw that many cards."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("HuntersInsight.HuntersInsightEffect", apply),
    Handler::trigger(
        "HuntersInsight.HuntersInsightTriggeredAbility",
        "new DealsCombatDamageToAPlayerOrPlaneswalkerTriggeredAbility(new DrawCardSourceControllerEffect(1), false)",
        check,
    ),
];

/// Creates an end-of-turn delayed trigger for the chosen creature.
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
            "on": {"e": "combat_damage_to_player_or_planeswalker"},
            "check": "HuntersInsight.HuntersInsightTriggeredAbility",
            "effects": [{"class": "DrawCardSourceControllerEffect", "amount": {"v": "x"}}],
            "optional": false,
            "rule": "Whenever this creature deals combat damage to a player or planeswalker, draw that many cards."
        }
    })) else {
        return Some(());
    };
    cx.run(game, d, &[effect]);
    Some(())
}

/// Verifies at damage time that `t.from_delayed` in `game.delayed_triggers` refers to `(target, zcc)` matching `t.entering`.
fn check(game: &Game, t: &StackItem) -> bool {
    if game
        .resolving_item
        .as_ref()
        .is_some_and(|r| r.card == t.card && r.ability == t.ability && r.from_delayed == t.from_delayed)
        || game
            .checking_item
            .as_ref()
            .is_some_and(|c| c.card == t.card && c.ability == t.ability && c.from_delayed == t.from_delayed)
    {
        return true;
    }
    let Some(h) = t.from_delayed else { return false };
    let Some(dt) = game.delayed_triggers.iter().find(|d| d.holder == h) else { return false };
    let Some(Target::Obj(target)) = dt.targets.first().and_then(|ts| ts.first().copied()) else {
        return false;
    };
    let Some(zcc) = dt.target_zcc.first().and_then(|zs| zs.first().copied()) else {
        return false;
    };
    let Some(source) = t.entering else { return false };
    source == target && game.obj(source).zone == Zone::Battlefield && game.obj(source).zcc == zcc
}
