//! Chaos Shrine's Black Crystal: "At the beginning of your upkeep, you may put a creature card exiled with Chaos
//! Shrine's Black Crystal onto the battlefield under your control with a finality counter on it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ChaosShrinesBlackCrystal.ChaosShrinesBlackCrystalEffect", apply)];

/// Lets the controller choose a creature card exiled with this permanent and put it onto the battlefield under their
/// control with a finality counter on it.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let (src, zcc) = cx.source;
    let mut possible: Vec<ObjId> = Vec::new();
    for &(s, z, c) in game.exiled_for_source.iter() {
        if s == src
            && z == zcc
            && game.obj(c).zone == Zone::Exile
            && game.has_type(c, CardType::Creature)
            && !possible.contains(&c)
        {
            possible.push(c);
        }
    }
    for &c in game.exile.iter() {
        if game.obj(c).exiled_with == Some((src, zcc))
            && game.has_type(c, CardType::Creature)
            && !possible.contains(&c)
        {
            possible.push(c);
        }
    }
    if possible.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, controller, &possible, &possible, 0, 1, "creature card exiled with this")?;
    if let Some(&card) = chosen.first() {
        if game.obj(card).zone == Zone::Exile {
            put_onto_battlefield(game, d, card, controller);
            if game.obj(card).zone == Zone::Battlefield {
                let n = counters_to_add(game, card, "finality", 1, Some(controller), true);
                if n > 0 {
                    game.obj_mut(card).add_counters("finality", n);
                    counters_put_triggers(game, card, "finality", n, Some(controller));
                }
            }
        }
    }
    Some(())
}
