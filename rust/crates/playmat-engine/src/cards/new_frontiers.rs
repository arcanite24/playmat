//! New Frontiers: "Each player may search their library for up to X basic land cards and put them onto the battlefield
//! tapped. Then each player who searched their library this way shuffles."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("NewFrontiers.NewFrontiersEffect", apply)];

/// In turn order starting from the controller, each player may search their library for up to X basic land cards,
/// put them onto the battlefield tapped, and shuffle their library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let amount = cx.item.x.max(0) as usize;
    let basic_land = Filter(vec![Pred::Supertype { s: "BASIC".into() }, Pred::Type { t: CardType::Land }]);
    for i in 0..game.seats() {
        let p = (you + i) % game.seats();
        if game.player(p).lost {
            continue;
        }
        let msg = format!("Search your library for up to {amount} basic lands?");
        if !choose_use(game, d, p, &msg)? {
            continue;
        }
        let found = search_library(game, d, p, &basic_land, 0, amount, src)?;
        if !found.is_empty() && !put_cards(game, d, p, &found, crate::card::PutCards::BattlefieldTapped) {
            return None;
        }
        let mut library = std::mem::take(&mut game.player_mut(p).library);
        game.rng.shuffle(&mut library);
        game.player_mut(p).library = library;
    }
    Some(())
}
