//! Dihada, Binder of Wills: "-3: Reveal the top four cards of your library. Put any number of legendary cards from
//! among them into your hand and the rest into your graveyard. Create a Treasure token for each card put into your
//! graveyard this way."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("DihadaBinderOfWills.DihadaFilterEffect", apply).tokens(&["TreasureToken"])];

/// Reveals the top four cards of the controller's library, puts any chosen legendary cards into hand, puts the
/// rest into the graveyard, and creates a Treasure token for each card put into the graveyard this way.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let lib = &game.player(you).library;
    let take = 4.min(lib.len());
    if take == 0 {
        return Some(());
    }
    let top: Vec<ObjId> = lib[lib.len() - take..].iter().rev().copied().collect();
    if log::kept(game) {
        let names = top.iter().map(|&c| log::object(game, c)).collect::<Vec<_>>().join(", ");
        log::inform(game, format!("{} reveals {}", log::player(you), names));
    }
    let legendary: Vec<ObjId> = top.iter().copied().filter(|&c| game.has_supertype(c, "LEGENDARY")).collect();
    let picked = if legendary.is_empty() {
        Vec::new()
    } else {
        choose_cards(game, d, you, &top, &legendary, 0, legendary.len(), "legendary cards to put into your hand")?
    };
    let mut to_graveyard = 0i32;
    for card in top {
        if picked.contains(&card) {
            if game.obj(card).zone == Zone::Library {
                game.move_to(card, Zone::Hand);
            }
        } else if game.obj(card).zone == Zone::Library {
            game.move_to(card, Zone::Graveyard);
            if game.obj(card).zone == Zone::Graveyard {
                to_graveyard += 1;
            }
        }
    }
    if to_graveyard > 0 {
        if let Some(token) = cx.tokens.first() {
            cx.create_tokens(game, d, token, to_graveyard);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
