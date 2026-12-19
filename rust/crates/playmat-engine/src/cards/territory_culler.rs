//! Territory Culler: "Landfall - Whenever a land you control enters, look at the top card of your library. If it's a
//! creature card, you may reveal it and put it into your hand. If you don't put the card into your hand, you may put
//! it into your graveyard."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TerritoryCuller.TerritoryCullerEffect", apply)];

/// Looks at the top card of your library. If it's a creature card, you may reveal and put it into your hand;
/// otherwise (or if declined), you may put it into your graveyard.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(&card) = game.player(you).library.first() else { return Some(()) };
    let name = game.obj(card).name().to_string();
    if game.has_type(card, CardType::Creature) {
        let message = format!("Put {name} into your hand?");
        if choose_use(game, d, you, &message)? {
            game.move_to(card, Zone::Hand);
            if game.obj(card).zone == Zone::Hand {
                return Some(());
            }
        }
    }
    let message = format!("Put {name} into your graveyard?");
    if choose_use(game, d, you, &message)? {
        game.move_to(card, Zone::Graveyard);
    }
    Some(())
}
