//! Mastermind Plum: "Whenever Mastermind Plum attacks, exile up to one target card from a graveyard. If an artifact
//! card was exiled this way, create a Treasure token."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("MastermindPlum.MastermindPlumEffect", apply).tokens(&["TreasureToken"])];

/// Exiles the targeted card(s) from graveyards; if an artifact card ends up in exile this way, creates a Treasure
/// token.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let cards: Vec<ObjId> = cx.objs(0).into_iter().filter(|&c| game.obj(c).zone == Zone::Graveyard).collect();
    if cards.is_empty() {
        return Some(());
    }
    let mut exiled_artifact = false;
    for card in cards {
        game.move_to(card, Zone::Exile);
        if game.obj(card).zone == Zone::Exile && game.has_type(card, CardType::Artifact) {
            exiled_artifact = true;
        }
    }
    if exiled_artifact {
        if let Some(token) = cx.tokens.first() {
            cx.create_tokens(game, d, token, 1);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
