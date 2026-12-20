//! Crovax the Cursed: "At the beginning of your upkeep, you may sacrifice a creature. If you do, put a +1/+1 counter
//! on Crovax. If you don't, remove a +1/+1 counter from Crovax."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CrovaxTheCursed.CrovaxTheCursedEffect", apply)];

/// optional creature sacrifice for a +1/+1 counter, otherwise removes a +1/+1 counter if present
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| !game.obj(id).phased_out && game.obj(id).controller == you && game.has_type(id, CardType::Creature))
        .collect();
    if !creatures.is_empty() && choose_use(game, d, you, "Sacrifice a creature?")? {
        let chosen = choose_cards_rounds_rule(game, d, you, &creatures, 1, 1, "sacrifice a creature")?;
        if let Some(&c) = chosen.first() {
            if game.obj(c).zone == Zone::Battlefield {
                let zcc = game.obj(c).zcc;
                sacrifice(game, c);
                let sacrificed = game.obj(c).zone != Zone::Battlefield || game.obj(c).zcc != zcc;
                if sacrificed && cx.source_on_battlefield(game) {
                    put_counters(game, src, "+1/+1", 1, you);
                }
            }
        }
    } else if cx.source_on_battlefield(game) && game.obj(src).counter("+1/+1") > 0 {
        game.obj_mut(src).add_counters("+1/+1", -1);
        game.obj_mut(src).counters.retain(|(_, k)| *k > 0);
    }
    Some(())
}
