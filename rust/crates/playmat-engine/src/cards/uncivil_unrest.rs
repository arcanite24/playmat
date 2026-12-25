//! Uncivil Unrest: "Nontoken creatures you control have riot.
//! If a creature you control with a +1/+1 counter on it would deal damage to a permanent or player, it deals double
//! that damage instead."

use super::*;
use crate::state::Grant;

pub const HANDLERS: &[Handler] = &[
    Handler::replacement_d("UncivilUnrest.UncivilUnrestRiotEffect", &[EventType::EntersBattlefield], riot_applies, riot_replace),
    Handler::replacement(
        "UncivilUnrest.UncivilUnrestDamageEffect",
        &[EventType::DamagePlayer, EventType::DamagePermanent],
        damage_applies,
        damage_replace,
    ),
];

/// Applies to nontoken creatures entering under your control.
fn riot_applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    let Some(id) = ev.target else { return false };
    let o = game.obj(id);
    ev.player == cx.controller && !o.token && game.has_type(id, CardType::Creature)
}

/// Gives the entering creature either a +1/+1 counter or haste (riot).
fn riot_replace(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx, ev: &mut Event) -> Option<bool> {
    let Some(id) = ev.target else { return Some(false) };
    let name = game.obj(id).name().to_string();
    let msg = format!("Have {name} enter the battlefield with a +1/+1 counter on it or with haste?");
    let counter = ask_choice_bool(game, d, cx.controller, msg, "+1/+1 counter", "Haste")?;
    if counter {
        add_counters_by(game, id, "+1/+1", 1, Some(cx.controller));
    } else {
        let zcc = game.obj(id).zcc;
        Arc::make_mut(&mut game.grants).push(Grant {
            target: id,
            zcc,
            ability: AbilityDef::HasteAbility,
            until_end_of_turn: false,
            until_turn_of: None,
        });
    }
    Some(false)
}

/// Applies when a creature you control with a +1/+1 counter on it would deal damage.
fn damage_applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    let Some(src) = ev.source else { return false };
    let o = game.obj(src);
    o.zone == Zone::Battlefield
        && o.controller == cx.controller
        && game.has_type(src, CardType::Creature)
        && o.counter("+1/+1") > 0
}

/// Doubles the damage dealt.
fn damage_replace(_game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    ev.amount = ev.amount.saturating_mul(2);
    false
}
