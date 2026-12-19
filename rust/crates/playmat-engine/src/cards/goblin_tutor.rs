//! Goblin Tutor: "Roll a six-sided die. If you roll a 1, Goblin Tutor has no effect. Otherwise, search your library
//! for the indicated card, reveal it, put it into your hand, then shuffle. 2 - A card named Goblin Tutor; 3 - An
//! enchantment; 4 - An artifact; 5 - A creature; 6 - An instant or sorcery."

use super::*;
use crate::card::{Filter, Pred};

pub const HANDLERS: &[Handler] = &[Handler::effect("GoblinTutor.GoblinTutorEffect", apply)];

/// Rolls a d6 and searches the controller's library for the matching card type on 2 through 6.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let roll = roll_die(game, you, 6, src);
    let filter = match roll {
        2 => Filter(vec![Pred::Name { n: "Goblin Tutor".into() }]),
        3 => Filter(vec![Pred::Type { t: CardType::Enchantment }]),
        4 => Filter(vec![Pred::Type { t: CardType::Artifact }]),
        5 => Filter(vec![Pred::Type { t: CardType::Creature }]),
        6 => Filter(vec![Pred::Or {
            xs: vec![Pred::Type { t: CardType::Instant }, Pred::Type { t: CardType::Sorcery }],
        }]),
        _ => return Some(()),
    };
    let chosen = search_library(game, d, you, &filter, 0, 1, src)?;
    if let Some(&card) = chosen.first() {
        let zcc = game.obj(src).zcc;
        game.revealed.push(crate::state::Revealed { source: src, zcc, paren: false, cards: vec![(card, Zone::Library)] });
        game.move_to(card, Zone::Hand);
    }
    let mut library = game.player(you).library.clone();
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}
