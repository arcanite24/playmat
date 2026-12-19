//! Izzet Chemister: "Haste. {R}, {T}: Exile target instant or sorcery card from your graveyard.
//! {1}{R}, {T}, Sacrifice Izzet Chemister: Cast any number of cards exiled with Izzet Chemister without paying their
//! mana costs."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("IzzetChemister.IzzetChemisterCastFromExileEffect", apply)];

/// Gathers cards exiled with this source (as it was before sacrificing itself) and lets the controller cast any
/// number of them without paying their mana costs via `cast_multiple_for_free`.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    let mut cards: Vec<ObjId> = Vec::new();
    for (s, z, c) in game.exiled_for_source.iter().copied() {
        if s == src
            && (z == zcc || z + 1 == zcc)
            && game.obj(c).zone == Zone::Exile
            && !cards.contains(&c)
        {
            cards.push(c);
        }
    }
    for c in game.exile.iter().copied() {
        if game.obj(c).exiled_with.is_some_and(|(s, z)| s == src && (z == zcc || z + 1 == zcc))
            && !cards.contains(&c)
        {
            cards.push(c);
        }
    }
    if cards.is_empty() {
        return Some(());
    }
    super::etali_primal_storm::cast_multiple_for_free(game, d, cx, you, cards)
}
