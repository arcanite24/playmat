//! Travel Through Caradhras: "Council's dilemma - Starting with you, each player votes for Redhorn Pass or Mines of
//! Moria. For each Redhorn Pass vote, search your library for a basic land card and put it onto the battlefield
//! tapped. If you search your library this way, shuffle. For each Mines of Moria vote, return a card from your
//! graveyard to your hand. Exile Travel Through Caradhras."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TravelThroughCaradhras.TravelThroughCaradhrasEffect", apply)];

/// Runs the two-choice council vote starting with you, searches for basic lands put onto the battlefield tapped for
/// each Redhorn Pass vote (then shuffles), and returns cards from your graveyard to your hand for each Mines of Moria
/// vote.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let mut redhorn = 0usize;
    let mut mines = 0usize;
    for k in 0..seats {
        let p = (you + k) % seats;
        if game.player(p).lost {
            continue;
        }
        let vote_redhorn = ask_choice_bool(
            game,
            d,
            p,
            "Vote for Redhorn Pass or Mines of Moria".into(),
            "Redhorn Pass (search for land)",
            "Mines of Moria (return from graveyard)",
        )?;
        if vote_redhorn {
            redhorn += 1;
            log::inform(game, format!("{} voted for Redhorn Pass (search for land)", log::player(p)));
        } else {
            mines += 1;
            log::inform(game, format!("{} voted for Mines of Moria (return from graveyard)", log::player(p)));
        }
    }
    if redhorn > 0 {
        let filter = Filter::of(vec![Pred::Type { t: CardType::Land }, Pred::Supertype { s: "BASIC".into() }]);
        // `TravelThroughCaradhras.java:83` uses `new TargetCardInLibrary(redhornPass, ...)` (`min == max == redhorn`).
        let chosen = search_library(game, d, you, &filter, redhorn, redhorn, cx.source_id())?;
        if !chosen.is_empty() && !put_cards(game, d, you, &chosen, crate::card::PutCards::BattlefieldTapped) {
            return None;
        }
        let mut library = std::mem::take(&mut game.player_mut(you).library);
        game.rng.shuffle(&mut library);
        game.player_mut(you).library = library;
    }
    if mines > 0 {
        let gy = game.player(you).graveyard.clone();
        if !gy.is_empty() {
            let count = mines.min(gy.len());
            let rule = item_rule(game, cx.item);
            let chosen = choose_cards(game, d, you, &gy, &gy, count, count, &rule)?;
            for c in chosen {
                if game.obj(c).zone == Zone::Graveyard {
                    game.move_to(c, Zone::Hand);
                }
            }
        }
    }
    Some(())
}
