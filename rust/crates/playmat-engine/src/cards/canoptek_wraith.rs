//! Canoptek Wraith: "When Canoptek Wraith deals combat damage to a player, you may pay {3} and sacrifice it. If you
//! do, choose a land you control. Then search your library for up to two basic land cards with the same name as the
//! chosen land, put them onto the battlefield tapped, then shuffle."

use super::*;
use crate::card::{Filter, Pred};

pub const HANDLERS: &[Handler] = &[Handler::effect("CanoptekWraith.CanoptekWraithEffect", apply)];

/// Chooses a land the controller controls (not targeted), searches their library for up to two basic land cards with
/// the same name, puts them onto the battlefield tapped, then shuffles.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let lands: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| game.obj(p).controller == you && game.has_type(p, CardType::Land))
        .collect();
    if lands.is_empty() {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, you, &lands, &lands, 1, 1, &rule)?;
    let Some(&land) = chosen.first() else {
        return Some(());
    };
    let land_name = game.obj(land).name().to_string();
    let filter = Filter(vec![
        Pred::Type { t: CardType::Land },
        Pred::Supertype { s: "BASIC".into() },
        Pred::Name { n: land_name },
    ]);
    let found = search_library_cards(game, d, you, &filter, 0, 2, cx.source_id())?;
    for c in found {
        put_onto_battlefield(game, d, c, you);
        if game.obj(c).zone == Zone::Battlefield {
            game.obj_mut(c).tapped = true;
        }
    }
    let mut library = std::mem::take(&mut game.player_mut(you).library);
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}
