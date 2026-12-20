//! Waste Management: "Kicker {3}{B}. Exile up to two target cards from a single graveyard. If this spell was
//! kicked, instead exile target player's graveyard. Create a 2/2 black Rogue creature token for each creature card
//! exiled this way."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("WasteManagement.WasteManagementEffect", apply).tokens(&["RogueToken"])];

/// Exiles the targeted graveyard cards (or all cards in target player's graveyard if kicked) and creates a 2/2
/// black Rogue token for each creature card exiled this way.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let cards: Vec<ObjId> = if cx.item.kicked {
        cx.player(0).map(|p| game.player(p).graveyard.clone()).unwrap_or_default()
    } else {
        cx.objs(0)
    };
    if cards.is_empty() {
        return Some(());
    }
    let mut exiled: Vec<ObjId> = Vec::new();
    for c in cards {
        if game.obj(c).zone == Zone::Graveyard {
            game.move_to(c, Zone::Exile);
            if game.obj(c).zone == Zone::Exile {
                exiled.push(c);
            }
        }
    }
    let count = exiled.iter().filter(|&&c| game.has_type(c, CardType::Creature)).count() as i32;
    if count > 0 {
        cx.create_tokens(game, d, &cx.tokens[0], count);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
