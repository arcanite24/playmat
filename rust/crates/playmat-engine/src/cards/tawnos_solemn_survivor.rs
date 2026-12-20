//! Tawnos, Solemn Survivor: "{1}{W}{U}{B}, {T}, Sacrifice two artifact tokens, Exile an artifact or creature card
//! from your graveyard: Create a token that's a copy of the exiled card, except it's an artifact in addition to its
//! other types. Activate only as a sorcery."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TawnosSolemnSurvivor.TawnosSolemnSurvivorEffect", apply)];

/// Creates a token copy of the card exiled to pay the activation cost, with Artifact added to its card types.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(&card) = cx.item.cost_exiled.first() else {
        return Some(());
    };
    token_copy_modified(game, d, card, cx.controller(), 1, &|def| {
        if !def.types.contains(&CardType::Artifact) {
            def.types.push(CardType::Artifact);
        }
    });
    if d.stopped() {
        return None;
    }
    Some(())
}
