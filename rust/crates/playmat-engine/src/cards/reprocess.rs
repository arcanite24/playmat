//! Reprocess: "Sacrifice any number of artifacts, creatures, and/or lands. Draw a card for each permanent sacrificed
//! this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Reprocess.ReprocessEffect", apply)];

/// Lets the controller sacrifice any number of artifacts, creatures, and/or lands they control, then draw a card for
/// each sacrificed.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let perms: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| {
            game.obj(p).controller == you
                && !game.obj(p).phased_out
                && (game.has_type(p, CardType::Artifact)
                    || game.has_type(p, CardType::Creature)
                    || game.has_type(p, CardType::Land))
        })
        .collect();
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, you, &perms, &perms, 0, usize::MAX, &rule)?;
    let mut amount = 0usize;
    for p in chosen {
        if game.obj(p).zone == Zone::Battlefield && !game.obj(p).phased_out {
            sacrifice(game, p);
            amount += 1;
        }
    }
    if amount > 0 {
        draw(game, you, amount);
    }
    Some(())
}
