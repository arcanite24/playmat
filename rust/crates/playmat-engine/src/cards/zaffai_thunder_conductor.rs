//! Zaffai, Thunder Conductor: "Magecraft - Whenever you cast or copy an instant or sorcery spell, scry 1. If that
//! spell's mana value is 5 or greater, create a 4/4 blue and red Elemental creature token. If that spell's mana value
//! is 10 or greater, Zaffai, Thunder Conductor deals 10 damage to an opponent chosen at random."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("ZaffaiThunderConductor.ZaffaiThunderConductorEffect", apply).tokens(&["Elemental44Token"]),
];

/// Scries 1, creates a 4/4 Elemental if the triggering spell has mana value 5+, and deals 10 damage to a random
/// opponent if its mana value is 10+.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let rule = item_rule(game, cx.item);
    if !scry(game, d, you, 1, &rule) {
        return None;
    }
    let mv = if let Some(spell) = cx.item.cast_spell {
        let on_stack =
            game.stack.iter().rev().find(|i| i.card == spell && i.ability.is_none() && i.delayed.is_none());
        if let Some(si) = on_stack {
            let c = &game.obj(spell).def.cost;
            c.mana_value() as i32 + si.x * c.x as i32
        } else if cx.item.x > 0 {
            cx.item.x
        } else {
            let o = game.obj(spell);
            o.lki_def.as_ref().unwrap_or(&o.def).mana_value() as i32
        }
    } else {
        cx.item.x
    };
    if mv < 5 {
        return Some(());
    }
    cx.create_tokens(game, d, &cx.tokens[0], 1);
    if mv < 10 {
        return Some(());
    }
    let opps: Vec<Seat> =
        (1..game.seats()).map(|i| (you + i) % game.seats()).filter(|&p| !game.player(p).lost).collect();
    if !opps.is_empty() {
        let idx = if opps.len() > 1 { game.rng.next_int_bound(opps.len() as i32) as usize } else { 0 };
        deal_damage(game, cx.source_id(), Target::Player(opps[idx]), 10, false);
    }
    Some(())
}
