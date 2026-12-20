//! Prowling Pangolin: "When Prowling Pangolin enters the battlefield, any player may sacrifice two creatures. If a
//! player does, sacrifice Prowling Pangolin."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ProwlingPangolin.ProwlingPangolinEffect", apply)];

/// In turn order starting with the controller, each player may sacrifice two creatures; if any does, sacrifice this.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let rule = item_rule(game, cx.item);
    let mut cost_paid = false;
    for offset in 0..seats {
        let p = (you + offset) % seats;
        if game.player(p).lost {
            continue;
        }
        let creatures: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&id| {
                let o = game.obj(id);
                o.controller == p && !o.phased_out && game.has_type(id, CardType::Creature)
            })
            .collect();
        if creatures.len() < 2 {
            continue;
        }
        if !choose_use(game, d, p, "Sacrifice two creatures?")? {
            continue;
        }
        let chosen = choose_cards(game, d, p, &creatures, &creatures, 2, 2, &rule)?;
        if chosen.len() == 2 {
            for c in chosen {
                if game.obj(c).zone == Zone::Battlefield {
                    sacrifice(game, c);
                }
            }
            cost_paid = true;
        }
    }
    if cost_paid && cx.source_on_battlefield(game) {
        sacrifice(game, cx.source_id());
    }
    Some(())
}
