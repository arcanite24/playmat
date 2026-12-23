//! Kasmina, Enigma Sage: "Each other planeswalker you control has the loyalty abilities of Kasmina, Enigma Sage.
//! +2: Scry 1. -X: Create a 0/0 green and blue Fractal creature token. Put X +1/+1 counters on it. -8: Search your
//! library for an instant or sorcery card that shares a color with this planeswalker, exile that card, then shuffle.
//! You may cast that card without paying its mana cost."

use super::*;
use crate::card::{Filter, Pred};

pub const HANDLERS: &[Handler] = &[
    Handler::continuous(
        "KasminaEnigmaSage.KasminaEnigmaSageGainAbilitiesEffect",
        other_your_pw,
        Layer::Ability(loyalty_abilities),
    ),
    Handler::effect("KasminaEnigmaSage.KasminaEnigmaSageSearchEffect", search_and_cast),
];

/// Matches each other planeswalker you control on the battlefield.
fn other_your_pw(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    id != cx.source
        && game.obj(id).zone == Zone::Battlefield
        && game.obj(id).controller == cx.controller
        && game.has_type(id, CardType::Planeswalker)
}

/// Grants Kasmina's own printed loyalty abilities (reading `def.abilities` to avoid recursive static cycles).
fn loyalty_abilities(game: &Game, cx: &StaticCx, _id: ObjId) -> Vec<AbilityDef> {
    game.obj(cx.source)
        .def
        .abilities
        .iter()
        .filter(|a| matches!(a, AbilityDef::LoyaltyAbility { .. }))
        .cloned()
        .collect()
}

/// Searches your library for an instant or sorcery card sharing a color with this planeswalker, exiles it, shuffles,
/// and optionally casts it without paying its mana cost.
fn search_and_cast(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src_colors = game.colors(cx.source_id());
    let mut filter = Filter(vec![Pred::Or {
        xs: vec![Pred::Type { t: CardType::Instant }, Pred::Type { t: CardType::Sorcery }],
    }]);
    if !src_colors.is_empty() {
        filter.0.push(Pred::Or {
            xs: src_colors.into_iter().map(|c| Pred::Color { c }).collect(),
        });
    } else {
        let mut library = game.player(you).library.clone();
        game.rng.shuffle(&mut library);
        game.player_mut(you).library = library;
        return Some(());
    }
    let found = search_library(game, d, you, &filter, 0, 1, cx.source_id())?;
    let card = found.first().copied();
    if let Some(c) = card {
        if game.obj(c).zone == Zone::Library {
            game.move_to(c, Zone::Exile);
        }
    }
    let mut library = game.player(you).library.clone();
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    if let Some(c) = card {
        if game.obj(c).zone == Zone::Exile {
            let prompt = format!("Cast {} without paying its mana cost?", game.obj(c).name());
            if choose_use(game, d, you, &prompt)? {
                let prev = game.any_time.replace(true);
                cast_free(game, d, you, c);
                game.any_time.set(prev);
            }
        }
    }
    Some(())
}
