//! Selvala's Charge: "Parley - Each player reveals the top card of their library. For each nonland card revealed this
//! way, you create a 3/3 green Elephant creature token. Then each player draws a card."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("SelvalasCharge.SelvalasChargeEffect", apply).tokens(&["ElephantToken"])];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let mut nonland = 0i32;
    for offset in 0..seats {
        let p = (you + offset) % seats;
        if game.player(p).lost {
            continue;
        }
        if let Some(&top) = game.player(p).library.first() {
            log::inform(game, format!("{} reveals {}", log::player(p), log::object(game, top)));
            if !game.has_type(top, CardType::Land) {
                nonland += 1;
            }
        }
    }
    if let Some(token) = cx.tokens.first().filter(|_| nonland > 0) {
        cx.create_tokens(game, d, token, nonland);
    }
    Some(())
}
