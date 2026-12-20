//! Traverse the Outlands: "Search your library for up to X basic land cards, where X is the greatest power among
//! creatures you control, put those cards onto the battlefield tapped, then shuffle."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TraverseTheOutlands.TraverseTheOutlandsEffect", apply)];

/// Computes the greatest power among creatures the controller controls (floor 0), searches for up to that many basic
/// land cards, puts them onto the battlefield tapped, then shuffles the library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut amount: i32 = 0;
    for p in game.battlefield.iter().copied() {
        if game.obj(p).controller == you && game.has_type(p, CardType::Creature) {
            let power = game.power_toughness(p).0;
            if power > amount {
                amount = power;
            }
        }
    }
    let filter = Filter(vec![Pred::Supertype { s: "BASIC".into() }, Pred::Type { t: CardType::Land }]);
    let chosen = search_library(game, d, you, &filter, 0, amount.max(0) as usize, cx.source_id())?;
    if !chosen.is_empty() {
        game.entering_together = chosen.clone();
        for &c in &chosen {
            if game.obj(c).zone == Zone::Library {
                enter_battlefield(game, d, c, you, false);
                if game.obj(c).zone == Zone::Battlefield {
                    game.obj_mut(c).tapped = true;
                }
            }
        }
        game.entering_together.clear();
    }
    let mut library = std::mem::take(&mut game.player_mut(you).library);
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}
