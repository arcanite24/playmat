//! Grist, the Hunger Tide: "As long as Grist, the Hunger Tide isn't on the battlefield, it's a 1/1 Insect creature
//! in addition to its other types. +1: Create a 1/1 black and green Insect creature token, then mill a card. If an
//! Insect card was milled this way, put a loyalty counter on Grist and repeat this process."

use super::*;
use crate::card::Amount;

pub const HANDLERS: &[Handler] = &[
    Handler::continuous(
        "GristTheHungerTide.GristTheHungerTideTypeEffect",
        not_on_battlefield,
        Layer::CardType(add_creature),
    )
    .and_layers(&[Layer::Type(add_insect)])
    .in_any_zone(),
    Handler::effect("GristTheHungerTide.GristTheHungerTideTokenEffect", token_and_mill)
        .tokens(&["IzoniInsectToken"]),
];

fn not_on_battlefield(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    id == cx.source && game.obj(id).zone != Zone::Battlefield
}

fn add_creature(_: &Game, _: &StaticCx, _: ObjId) -> Vec<CardType> {
    vec![CardType::Creature]
}

fn add_insect(_: &Game, _: &StaticCx, _: ObjId) -> Vec<String> {
    vec!["Insect".into()]
}

fn token_and_mill(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(token) = cx.tokens.first() else {
        return Some(());
    };
    loop {
        cx.create_tokens(game, d, token, 1);
        if d.stopped() {
            return None;
        }
        let milled = game.player(you).library.first().copied();
        cx.run(game, d, &[EffectDef::MillCardsControllerEffect { amount: Amount::Fixed(1) }]);
        if d.stopped() {
            return None;
        }
        let Some(card) = milled else {
            break;
        };
        let is_insect = game.has_subtype(card, "Insect")
            || (game.obj(card).zone != Zone::Battlefield && game.obj(card).def.name == "Grist, the Hunger Tide");
        if game.obj(card).zone == Zone::Library || !is_insect {
            break;
        }
        if cx.source_on_battlefield(game) {
            add_counters_by(game, cx.source_id(), "loyalty", 1, Some(you));
        }
    }
    Some(())
}
