//! Wand of Denial: "{T}: Look at the top card of target player's library. If it's a nonland card, you may pay 2 life.
//! If you do, put it into that player's graveyard."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("WandOfDenial.WandOfDenialEffect", apply)];

/// Looks at the top card of target player's library; if it is nonland and the controller has at least 2 life, offers
/// to pay 2 life to put it into its owner's graveyard.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target_p) = cx.player(0) else {
        return Some(());
    };
    let Some(card) = game.player(target_p).library.first().copied() else {
        return Some(());
    };
    let src = cx.source_id();
    let src_name = game.obj(src).name().to_string();
    let card_name = game.obj(card).name().to_string();
    log::inform(game, format!("{src_name}: {} looks at {}", log::player(you), log::object(game, card)));
    if !game.has_type(card, CardType::Land)
        && game.player(you).life >= 2
        && choose_use(game, d, you, &format!("Pay 2 life to put {card_name} into graveyard?"))?
    {
        lose_life_by(game, you, 2, Some(src), false);
        game.move_to(card, Zone::Graveyard);
    }
    Some(())
}
