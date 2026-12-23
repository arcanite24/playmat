//! Mishra, Artificer Prodigy: "Whenever you cast an artifact spell, you may search your graveyard, hand, and/or
//! library for a card with the same name as that spell and put it onto the battlefield. If you search your library,
//! shuffle."

use super::*;
use crate::card::{Filter, Pred};

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "MishraArtificerProdigy.MishraArtificerProdigyTriggeredAbility",
        "new SpellCastControllerTriggeredAbility(new MishraArtificerProdigyEffect(), StaticFilters.FILTER_SPELL_AN_ARTIFACT, true, SetTargetPointer.SPELL)",
        any_batch,
    ),
    Handler::effect("MishraArtificerProdigy.MishraArtificerProdigyEffect", apply),
];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(spell) = cx.obj(0) else { return Some(()) };
    let name = game.obj(spell).def.name.clone();
    let mut card: Option<ObjId> = None;

    if choose_use(game, d, you, "Search your graveyard?")? {
        let pool: Vec<ObjId> = game
            .player(you)
            .graveyard
            .iter()
            .copied()
            .filter(|&id| game.obj(id).def.name == name)
            .collect();
        if !pool.is_empty() {
            let chosen = pick_objects(game, d, you, &pool, 1, 1)?;
            card = chosen.first().copied();
        }
    }
    if card.is_none() && choose_use(game, d, you, "Search your hand?")? {
        let pool: Vec<ObjId> = game
            .player(you)
            .hand
            .iter()
            .copied()
            .filter(|&id| game.obj(id).def.name == name)
            .collect();
        if !pool.is_empty() {
            let chosen = pick_objects(game, d, you, &pool, 0, 1)?;
            card = chosen.first().copied();
        }
    }
    if card.is_none() && choose_use(game, d, you, "Search your library?")? {
        let filter = Filter(vec![Pred::Name { n: name.clone() }]);
        let found = search_library(game, d, you, &filter, 0, 1, cx.source_id())?;
        card = found.first().copied();
        let mut library = std::mem::take(&mut game.player_mut(you).library);
        game.rng.shuffle(&mut library);
        game.player_mut(you).library = library;
    }
    if let Some(c) = card {
        if !put_cards(game, d, you, &[c], crate::card::PutCards::Battlefield) {
            return None;
        }
    }
    Some(())
}
