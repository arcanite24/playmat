//! Chrome Courier: "When this creature enters, reveal the top two cards of your library. Put one of them into your hand
//! and the other into your graveyard. If you put an artifact card into your hand this way, you gain 3 life."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ChromeCourier.ChromeCourierEffect", apply)];

/// Reveals the top two cards of the controller's library, puts one into hand and the other into graveyard, and gains
/// 3 life if the card put into hand was an artifact.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let cards: Vec<ObjId> = game.player(controller).library.iter().copied().take(2).collect();
    if cards.is_empty() {
        return Some(());
    }
    if crate::log::kept(game) {
        let names: Vec<String> = cards.iter().map(|&c| crate::log::object(game, c)).collect();
        let line = format!("{} reveals {} ({}).", crate::log::player(controller), names.join(", "), crate::log::object(game, cx.source_id()));
        crate::log::inform(game, line);
    }
    let picked = if cards.len() == 1 {
        Some(cards[0])
    } else {
        choose_cards(game, d, controller, &cards, &cards, 1, 1, "card to put into your hand")?
            .first()
            .copied()
    };
    if let Some(card) = picked {
        let is_artifact = game.has_type(card, CardType::Artifact);
        game.move_to(card, Zone::Hand);
        for other in cards {
            if other != card {
                game.move_to(other, Zone::Graveyard);
            }
        }
        if is_artifact {
            gain_life(game, controller, 3);
        }
    } else {
        for other in cards {
            game.move_to(other, Zone::Graveyard);
        }
    }
    Some(())
}
