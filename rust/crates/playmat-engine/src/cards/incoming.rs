//! Incoming!: "Each player searches their library for any number of artifact, creature, enchantment, and/or land
//! cards, puts them onto the battlefield, then shuffles."

use super::*;
use crate::card::{Filter, Pred};

pub const HANDLERS: &[Handler] = &[Handler::effect("Incoming.IncomingEffect", apply)];

/// Each player in turn order starting with the controller searches their library for any number of artifact,
/// creature, enchantment, and/or land cards, puts them onto the battlefield, and shuffles.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let ctrl = cx.controller();
    let src = cx.source_id();
    let filter = Filter(vec![Pred::Or {
        xs: vec![
            Pred::Type { t: CardType::Artifact },
            Pred::Type { t: CardType::Creature },
            Pred::Type { t: CardType::Enchantment },
            Pred::Type { t: CardType::Land },
        ],
    }]);
    for k in 0..game.seats() {
        let p = (ctrl + k) % game.seats();
        if game.player(p).lost {
            continue;
        }
        if cards::cant_search_library(game, p, p, src) {
            continue;
        }
        let chosen = search_library(game, d, p, &filter, 0, usize::MAX, src)?;
        for c in chosen {
            if game.obj(c).zone == Zone::Library {
                enter_battlefield(game, d, c, p, false);
            }
        }
        if game.player(p).library.len() >= 2 {
            let mut lib = std::mem::take(&mut game.player_mut(p).library);
            game.rng.shuffle(&mut lib);
            game.player_mut(p).library = lib;
        }
    }
    Some(())
}
