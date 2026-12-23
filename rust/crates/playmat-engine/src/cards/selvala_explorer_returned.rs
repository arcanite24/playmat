//! Selvala, Explorer Returned: "Parley - {T}: Each player reveals the top card of their library. For each nonland
//! card revealed this way, add {G} and you gain 1 life. Then each player draws a card."

use super::*;
use crate::card::Mana;

pub const HANDLERS: &[Handler] = &[Handler::effect(
    "SelvalaExplorerReturned.SelvalaExplorerReturnedEffect",
    apply,
)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut nonlands = 0i32;
    for offset in 0..game.seats() {
        let p = (you + offset) % game.seats();
        if game.player(p).lost {
            continue;
        }
        if let Some(&top) = game.player(p).library.first() {
            if log::kept(game) {
                log::inform(game, format!("{} reveals {}", log::player(p), log::object(game, top)));
            }
            if !game.has_type(top, CardType::Land) {
                nonlands += 1;
            }
        }
    }
    if nonlands > 0 {
        gain_life(game, you, nonlands);
        let snow = game.is_snow(cx.source_id());
        game.player_mut(you).add_pool_mana(Mana::of(Color::G, nonlands as u32), snow, false);
    }
    Some(())
}
