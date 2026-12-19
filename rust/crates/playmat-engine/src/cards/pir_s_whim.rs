//! Pir's Whim: "For each player, choose friend or foe. Each friend searches their library for a land card, puts it
//! onto the battlefield tapped, then shuffles. Each foe sacrifices an artifact or enchantment they control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PirsWhim.PirsWhimEffect", apply).filters(&[
    "StaticFilters.FILTER_CARD_LAND",
    "StaticFilters.FILTER_PERMANENT_ARTIFACT_OR_ENCHANTMENT",
])];

/// Chooses friend or foe for each player in turn order; each friend searches for a land tapped and shuffles, and each
/// foe sacrifices an artifact or enchantment.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let mut friends = Vec::new();
    let mut foes = Vec::new();
    for i in 0..seats {
        let p = (you + i) % seats;
        if game.player(p).lost {
            continue;
        }
        if choose_use(game, d, you, &format!("Is {} friend or foe?", log::player(p)))? {
            friends.push(p);
        } else {
            foes.push(p);
        }
    }
    let land_filter = cx.filters.first()?;
    for p in friends {
        if game.player(p).lost {
            continue;
        }
        let chosen = search_library(game, d, p, land_filter, 0, 1, cx.source_id())?;
        if !chosen.is_empty() && !put_cards(game, d, p, &chosen, crate::card::PutCards::BattlefieldTapped) {
            return None;
        }
        let mut library = std::mem::take(&mut game.player_mut(p).library);
        game.rng.shuffle(&mut library);
        game.player_mut(p).library = library;
    }
    let perm_filter = cx.filters.get(1)?;
    for p in foes {
        if game.player(p).lost {
            continue;
        }
        let eff = EffectDef::SacrificeEffect { filter: perm_filter.clone(), amount: crate::card::Amount::Fixed(1) };
        cx.run_on(game, d, &[eff], vec![Target::Player(p)]);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
