//! Fraying Line: "When Fraying Line enters the battlefield, put a rope counter on target creature you control. At the
//! beginning of each player's upkeep, that player may pay {2}. If they do, they put a rope counter on a creature they
//! control. Otherwise, exile Fraying Line and each creature without a rope counter on it, then remove all rope counters
//! from all creatures."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[Handler::effect("FrayingLine.FrayingLineEffect", apply)];

/// Active player may pay {2} to put a rope counter on a creature they control; otherwise exile Fraying Line and each
/// creature without a rope counter, then remove all rope counters from all creatures.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = game.active else { return Some(()) };
    let cost = ManaCost::parse("{2}").unwrap_or_default();
    let paid = if can_pay(game, player, &cost) && choose_use(game, d, player, "Pay {2}?")? {
        let ok = pay_mana(game, d, player, &cost);
        if d.stopped() {
            return None;
        }
        ok
    } else {
        if d.stopped() {
            return None;
        }
        false
    };
    if paid {
        // Matches upstream XMage FrayingLine.java lines 96 & 99-101: `contains(FILTER_CONTROLLED_CREATURE, source, ...)`
        // checks whether Fraying Line's controller (`cx.controller()`) controls a creature, then
        // `player.choose(outcome, target, source, game)` lets the active player (`player`) pick a creature they control.
        let controller_has_creature = game.battlefield.iter().copied().any(|p| {
            game.obj(p).controller == cx.controller()
                && game.has_type(p, CardType::Creature)
                && !game.obj(p).phased_out
        });
        if !controller_has_creature {
            return Some(());
        }
        let creatures: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&p| {
                game.obj(p).controller == player && game.has_type(p, CardType::Creature) && !game.obj(p).phased_out
            })
            .collect();
        if creatures.is_empty() {
            return Some(());
        }
        // Java's `player.choose(outcome, target, source, game)` always prompts even with a single legal creature.
        let q = Query::Target { players: Vec::new(), objs: creatures, required: true };
        let chosen = match ask(game, d, player, &q) {
            Answer::Obj(id) => Some(id),
            Answer::Stop => return None,
            _ => None,
        };
        if let Some(target) = chosen {
            if game.obj(target).zone == Zone::Battlefield {
                add_counters_by(game, target, "rope", 1, Some(player));
            }
        }
        return Some(());
    }
    let mut to_exile: Vec<ObjId> = Vec::new();
    if cx.source_on_battlefield(game) {
        to_exile.push(cx.source_id());
    }
    for &p in game.battlefield.iter() {
        if !game.obj(p).phased_out
            && game.has_type(p, CardType::Creature)
            && game.obj(p).counter("rope") <= 0
            && !to_exile.contains(&p)
        {
            to_exile.push(p);
        }
    }
    for p in to_exile {
        if game.obj(p).zone == Zone::Battlefield {
            game.move_to(p, Zone::Exile);
        }
    }
    let remaining: Vec<ObjId> = game.battlefield.iter().copied().collect();
    for p in remaining {
        if game.obj(p).zone == Zone::Battlefield && !game.obj(p).phased_out && game.has_type(p, CardType::Creature) {
            game.obj_mut(p).counters.retain(|(k, _)| k != "rope");
        }
    }
    Some(())
}
