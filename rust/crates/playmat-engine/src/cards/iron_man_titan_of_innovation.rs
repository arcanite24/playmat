//! Iron Man, Titan of Innovation: "Genius Industrialist: Whenever Iron Man attacks, create a Treasure token, then you
//! may sacrifice a noncreature artifact. If you do, search your library for an artifact card with mana value equal to
//! 1 plus the sacrificed artifact's mana value, put it onto the battlefield tapped, then shuffle."

use super::*;
use crate::card::{Cmp, Filter, Pred};

pub const HANDLERS: &[Handler] = &[Handler::effect("IronManTitanOfInnovation.IronManTitanOfInnovationEffect", apply)];

/// Optionally sacrifices a noncreature artifact you control; if sacrificed, searches your library for an artifact card
/// with mana value equal to 1 plus the sacrificed artifact's mana value, puts it onto the battlefield tapped, then
/// shuffles.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let artifacts: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            !game.obj(id).phased_out
                && game.obj(id).controller == you
                && game.has_type(id, CardType::Artifact)
                && !game.has_type(id, CardType::Creature)
        })
        .collect();
    if artifacts.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &artifacts, &artifacts, 0, 1, &item_rule(game, cx.item))?;
    let Some(&perm) = chosen.first() else { return Some(()) };
    if game.obj(perm).zone != Zone::Battlefield {
        return Some(());
    }
    let mv = game.obj(perm).def.mana_value() as i32 + 1;
    sacrifice(game, perm);
    if game.obj(perm).zone == Zone::Battlefield {
        return Some(());
    }
    let filter = Filter(vec![Pred::Type { t: CardType::Artifact }, Pred::Mv { cmp: Cmp::EqualTo, n: mv }]);
    let found = search_library(game, d, you, &filter, 1, 1, cx.source_id())?;
    if let Some(&card) = found.first() {
        enter_battlefield(game, d, card, you, false);
        if game.obj(card).zone == Zone::Battlefield {
            game.obj_mut(card).tapped = true;
        }
    }
    let mut library = std::mem::take(&mut game.player_mut(you).library);
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}
