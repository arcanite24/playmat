//! Shai-Hulud: "When this creature enters, destroy all artifacts and enchantments. For each player who controlled a
//! permanent destroyed this way, search your library for a basic land card or a Desert card. Put those cards onto the
//! battlefield tapped, then shuffle."

use super::*;
use crate::card::{Filter, Pred};
use std::collections::HashSet;

pub const HANDLERS: &[Handler] = &[Handler::effect("ShaiHulud.ShaiHuludEffect", apply)];

/// Destroys all artifacts and enchantments, then searches the controller's library for up to one basic land or Desert
/// card per distinct controller of a destroyed permanent, puts them onto the battlefield tapped, and shuffles.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let mut affected: HashSet<Seat> = HashSet::new();
    for p in game.battlefield.iter().copied().collect::<Vec<_>>() {
        if game.has_type(p, CardType::Artifact) || game.has_type(p, CardType::Enchantment) {
            let ctrl = game.obj(p).controller;
            let zone_before = game.obj(p).zone;
            let zcc_before = game.obj(p).zcc;
            destroy(game, p);
            if game.obj(p).zone != zone_before || game.obj(p).zcc != zcc_before {
                affected.insert(ctrl);
            }
        }
    }
    if affected.is_empty() {
        let mut library = std::mem::take(&mut game.player_mut(you).library);
        game.rng.shuffle(&mut library);
        game.player_mut(you).library = library;
        return Some(());
    }
    let filter = Filter(vec![Pred::Or {
        xs: vec![
            Pred::And {
                xs: vec![Pred::Type { t: CardType::Land }, Pred::Supertype { s: "BASIC".into() }],
            },
            Pred::Subtype { s: "Desert".into() },
        ],
    }]);
    let found = search_library(game, d, you, &filter, 0, affected.len(), src)?;
    if !found.is_empty() && !put_cards(game, d, you, &found, crate::card::PutCards::BattlefieldTapped) {
        return None;
    }
    let mut library = std::mem::take(&mut game.player_mut(you).library);
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}
