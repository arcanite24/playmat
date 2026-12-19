//! Countryside Crusher: "At the beginning of your upkeep, reveal the top card of your library. If it's a land card,
//! put it into your graveyard and repeat this process."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CountrysideCrusher.CountrysideCrusherEffect", apply)];

/// Reveals cards from the top of the controller's library until a nonland card or empty library is reached, putting
/// each revealed land card into the graveyard.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let mut revealed = Vec::new();
    while let Some(card) = game.player(controller).library.first().copied() {
        revealed.push((card, Zone::Library));
        if game.has_type(card, CardType::Land) {
            game.move_to(card, Zone::Graveyard);
        } else {
            break;
        }
    }
    if !revealed.is_empty() {
        if log::kept(game) {
            let src_name = game.obj(cx.source_id()).def.name.clone();
            let names = revealed.iter().map(|(c, _)| log::object(game, *c)).collect::<Vec<_>>().join(", ");
            log::inform(game, format!("{} reveals {names} ({src_name})", log::player(controller)));
        }
        game.revealed.push(crate::state::Revealed {
            source: cx.source_id(),
            zcc: cx.source.1,
            paren: false,
            cards: revealed,
        });
    }
    Some(())
}
