//! Boiling Rock Rioter: "Whenever this creature attacks, you may cast an Ally spell from among cards you own exiled
//! with this creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BoilingRockRioter.BoilingRockRioterEffect", apply)];

/// Offer to cast one Ally card the controller owns from among cards exiled with this creature, paying its costs.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    let cards: Vec<ObjId> = game
        .exile
        .iter()
        .copied()
        .filter(|c| {
            let o = game.obj(*c);
            o.owner == you
                && o.def.subtypes.iter().any(|s| s == "Ally")
                && (o.exiled_with == Some((src, zcc))
                    || game.exiled_for_source.iter().any(|(s, z, id)| *s == src && *z == zcc && *id == *c))
        })
        .collect();
    if cards.is_empty() {
        return Some(());
    }
    let message = "Cast an Ally spell from among cards you own exiled with this creature?";
    if !choose_use(game, d, you, message)? {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let Some(&card) = choose_cards(game, d, you, &cards, &cards, 1, 1, &rule)?.first() else {
        return Some(());
    };
    if game.obj(card).zone != Zone::Exile {
        return Some(());
    }
    cast_allowed(game, d, you, card);
    (!d.stopped()).then_some(())
}
