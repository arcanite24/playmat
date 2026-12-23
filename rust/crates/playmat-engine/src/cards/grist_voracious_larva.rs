//! Grist, Voracious Larva // Grist, the Plague Swarm:
//! - Front: "Whenever Grist, Voracious Larva or another creature you control enters, if it entered from your graveyard
//!   or you cast it from your graveyard, you may pay {G}. If you do, exile Grist, then return it to the battlefield
//!   transformed under its owner's control."
//! - Back +1: "Create a 1/1 black and green Insect creature token, then mill two cards. Put a deathtouch counter on
//!   the token if a black card was milled this way."
//! - Back -6: "For each creature card in your graveyard, create a token that's a copy of it, except it's a 1/1 black
//!   and green Insect."

use super::*;
use crate::card::Amount;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "GristVoraciousLarva.GristVoraciousLarvaTriggeredAbility",
        "new EntersBattlefieldThisOrAnotherTriggeredAbility(new DoIfCostPaid(new ExileAndReturnSourceEffect(PutCards.BATTLEFIELD_TRANSFORMED, Pronoun.IT), new ManaCostsImpl<>(\"{G}\")), StaticFilters.FILTER_PERMANENT_CREATURE, false, true)",
        from_your_graveyard,
    ),
    Handler::effect("GristVoraciousLarva.GristThePlagueSwarmPlus1Effect", plus_one).tokens(&["IzoniInsectToken"]),
    Handler::effect("GristVoraciousLarva.GristThePlagueSwarmMinus6Effect", minus_six),
];

fn entered_from_or_cast_from_grave(game: &Game, id: ObjId) -> bool {
    let o = game.obj(id);
    o.entered_from == Some(Zone::Graveyard)
        || (o.entered_from == Some(Zone::Stack) && o.cast_from == Some(Zone::Graveyard))
}

fn from_your_graveyard(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    if let Some(id) = item.entering {
        return entered_from_or_cast_from_grave(game, id);
    }
    if let Some(Target::Obj(id)) = item.targets.first().and_then(|g| g.first()) {
        return entered_from_or_cast_from_grave(game, *id);
    }
    entered_from_or_cast_from_grave(game, item.card)
}

fn plus_one(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(token) = cx.tokens.first() else { return Some(()) };
    let before_bf: Vec<ObjId> = game.battlefield.iter().copied().collect();
    cx.create_tokens(game, d, token, 1);
    if d.stopped() {
        return None;
    }
    let tokens: Vec<ObjId> = game.battlefield.iter().copied().filter(|id| !before_bf.contains(id)).collect();
    let before_gy: Vec<ObjId> = game.player(you).graveyard.clone();
    cx.run(game, d, &[EffectDef::MillCardsControllerEffect { amount: Amount::Fixed(2) }]);
    if d.stopped() {
        return None;
    }
    let black_milled = game
        .player(you)
        .graveyard
        .iter()
        .copied()
        .any(|c| !before_gy.contains(&c) && game.colors(c).contains(&Color::B));
    if black_milled {
        for t in tokens {
            if game.obj(t).zone == Zone::Battlefield {
                add_counters_by(game, t, "deathtouch", 1, Some(you));
            }
        }
    }
    Some(())
}

fn minus_six(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let creatures: Vec<ObjId> = game
        .player(you)
        .graveyard
        .iter()
        .copied()
        .filter(|&c| game.has_type(c, CardType::Creature))
        .collect();
    for card in creatures {
        token_copy_modified(game, d, card, you, 1, &|def| {
            def.remove_pt_cda();
            def.power = 1;
            def.toughness = 1;
            def.colors = vec![Color::B, Color::G];
            def.subtypes = vec!["Insect".into()];
        });
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
