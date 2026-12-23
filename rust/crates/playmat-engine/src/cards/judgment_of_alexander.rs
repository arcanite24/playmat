//! Judgment of Alexander: "Prevent all damage that would be dealt to you this turn by sources your opponents control.
//! Whenever damage from a creature is prevented this way, each commander creature you control deals damage equal to
//! its power to that creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "JudgmentOfAlexander.JudgmentOfAlexanderPreventionEffect",
    &[EventType::DamagePlayer],
    applies,
    replace,
)];

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    cx.preventable(ev, false)
        && ev.amount >= 1
        && ev.player == cx.controller
        && ev.source.is_some_and(|s| cx.opponent(game.obj(s).controller))
}

fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let prevented = cx.prevent(ev, i32::MAX);
    if prevented <= 0 {
        return false;
    }
    let Some(attacker) = ev.source else {
        return false;
    };
    if game.obj(attacker).zone != Zone::Battlefield || !game.has_type(attacker, CardType::Creature) {
        return false;
    }
    let commanders: Vec<(ObjId, i32)> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            o.controller == cx.controller && o.is_commander && game.has_type(id, CardType::Creature)
        })
        .map(|id| (id, game.power_toughness(id).0))
        .collect();
    for (cmd, power) in commanders {
        if power > 0 && game.obj(attacker).zone == Zone::Battlefield {
            deal_damage(game, cmd, Target::Obj(attacker), power, false);
        }
    }
    false
}
