//! Legate Lanius, Caesar's Ace: "Decimate - When Legate Lanius enters, each opponent sacrifices a tenth of the
//! creatures they control, rounded up."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("LegateLaniusCaesarsAce.LegateLaniusCaesarsAceSacrificeEffect", apply)];

/// Each opponent chooses a tenth of their active creatures (rounded up), then all chosen creatures are sacrificed.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let rule = item_rule(game, cx.item);
    let mut to_sac = Vec::new();
    for k in 1..game.seats() {
        let opp = (you + k) % game.seats();
        if game.player(opp).lost {
            continue;
        }
        let creatures: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&p| {
                let o = game.obj(p);
                o.controller == opp && !o.phased_out && game.has_type(p, CardType::Creature)
            })
            .collect();
        let num = creatures.len().div_ceil(10);
        let num_targets = num.min(creatures.len());
        if num_targets < 1 {
            continue;
        }
        let chosen = choose_cards(game, d, opp, &creatures, &creatures, num_targets, num_targets, &rule)?;
        to_sac.extend(chosen);
    }
    for p in to_sac {
        sacrifice(game, p);
    }
    Some(())
}
