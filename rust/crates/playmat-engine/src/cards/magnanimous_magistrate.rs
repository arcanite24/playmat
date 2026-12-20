//! Magnanimous Magistrate: "Magnanimous Magistrate enters the battlefield with five reprieve counters on it.
//! Whenever another nontoken creature you control dies, if its mana value was 1 or greater, you may remove that many
//! reprieve counters from Magnanimous Magistrate. If you do, return that card to the battlefield under its owner's
//! control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MagnanimousMagistrate.MagnanimousMagistrateEffect", apply)];

/// Offers to remove reprieve counters equal to the died creature's mana value and return that card to the
/// battlefield under its owner's control.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let Some((died, _)) = cx.item.died else {
        return Some(());
    };
    let mv = game.obj(died).def.mana_value() as i32;
    if mv < 1 {
        return Some(());
    }
    let cards: Vec<ObjId> = cx.objs(0).into_iter().filter(|&c| game.obj(c).zone == Zone::Graveyard).collect();
    if cards.is_empty() {
        return Some(());
    }
    let src = cx.source_id();
    if game.obj(src).counter("reprieve") < mv {
        return Some(());
    }
    let you = cx.controller();
    let name = game.obj(src).name().to_string();
    if !choose_use(game, d, you, &format!("Remove {mv} reprieve counters from {name}?"))? {
        return Some(());
    }
    let ob = game.obj_mut(src);
    ob.add_counters("reprieve", -mv);
    ob.counters.retain(|(_, k)| *k > 0);
    for c in cards {
        if game.obj(c).zone == Zone::Graveyard {
            let owner = game.obj(c).owner;
            put_onto_battlefield(game, d, c, owner);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
