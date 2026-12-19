//! Rally the Horde: "Exile the top card of your library. Exile the top card of your library. Exile the top card of your
//! library. If the last card exiled isn't a land, repeat this process. Create a 1/1 red Warrior creature token for
//! each nonland card exiled this way."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("RallyTheHorde.RallyTheHordeEffect", apply).tokens(&["RedWarriorToken"])];

fn exile_top_is_nonland(game: &mut Game, seat: Seat) -> Option<bool> {
    let &card = game.player(seat).library.first()?;
    game.move_to(card, Zone::Exile);
    Some(!game.has_type(card, CardType::Land))
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut nonlands = 0;
    while !game.player(you).library.is_empty() {
        if let Some(is_nonland) = exile_top_is_nonland(game, you) {
            if is_nonland {
                nonlands += 1;
            }
        }
        if let Some(is_nonland) = exile_top_is_nonland(game, you) {
            if is_nonland {
                nonlands += 1;
            }
        }
        if let Some(is_nonland) = exile_top_is_nonland(game, you) {
            if !is_nonland {
                break;
            }
            nonlands += 1;
        }
    }
    if let Some(token) = cx.tokens.first() {
        cx.create_tokens(game, d, token, nonlands);
    }
    Some(())
}
