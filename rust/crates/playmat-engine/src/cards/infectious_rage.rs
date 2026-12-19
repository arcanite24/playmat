//! Infectious Rage: "When enchanted creature dies, choose a creature at random Infectious Rage can enchant. Return
//! this card to the battlefield attached to that creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("InfectiousRage.InfectiousRageReattachEffect", apply)];

/// Chooses a random creature Infectious Rage can legally enchant and returns it to the battlefield attached to it.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let aura = cx.source_id();
    let o = game.obj(aura);
    if o.zone != Zone::Graveyard || (o.zcc != cx.source.1 && o.zcc != cx.source.1 + 1) {
        return Some(());
    }
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| {
            game.obj(p).zone == Zone::Battlefield
                && !game.obj(p).phased_out
                && game.has_type(p, CardType::Creature)
                && !game.protected_from(p, aura)
        })
        .collect();
    if creatures.is_empty() {
        if log::kept(game) {
            let line = format!("No valid creatures for {}to enchant.", log::object(game, aura));
            log::inform(game, line);
        }
        return Some(());
    }
    let idx = if creatures.len() > 1 {
        game.rng.next_int_bound(creatures.len() as i32) as usize
    } else {
        0
    };
    let target = creatures[idx];
    let target_zcc = game.obj(target).zcc;
    game.attach_entering = Some((aura, target, target_zcc));
    enter_battlefield(game, d, aura, cx.controller(), false);
    if game.attach_entering.is_some_and(|(a, _, _)| a == aura) {
        game.attach_entering = None;
    }
    Some(())
}
