//! Infernal Offering: "Choose an opponent. You and that player each sacrifice a creature. Each player who
//! sacrificed a creature this way draws two cards."

use super::*;
use crate::card::{Filter, Pred, TargetDef};

pub const HANDLERS: &[Handler] = &[
    Handler::effect("InfernalOffering.InfernalOfferingSacrificeEffect", apply),
    Handler::effect("InfernalOffering.InfernalOfferingReturnEffect", return_creatures),
];

/// Chooses an opponent. You return a creature card from your graveyard to the battlefield, then that player does.
fn return_creatures(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let ctrl = cx.controller();
    let opps: Vec<Seat> =
        (1..game.seats()).map(|k| (ctrl + k) % game.seats()).filter(|&p| !game.player(p).lost).collect();
    if opps.is_empty() {
        return Some(());
    }
    let opp = loop {
        match ask(game, d, ctrl, &Query::Target { players: opps.clone(), objs: Vec::new(), required: true }) {
            Answer::Player(p) if opps.contains(&p) => break p,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    let rule = item_rule(game, cx.item);
    let filter = Filter::of(vec![Pred::Owner { who: "you".into() }, Pred::Type { t: CardType::Creature }]);
    let tdef = TargetDef::TargetCardInGraveyard {
        filter,
        min: 1,
        max: 1,
        single: false,
        max_x: false,
        x_count: false,
        count: None,
        permanents: None,
        exiled: None,
    };
    for p in [ctrl, opp] {
        let Some(chosen) = choose_target(game, d, p, &tdef, Some(cx.source_id()), &rule, false) else {
            if d.stopped() {
                return None;
            }
            continue;
        };
        if let Some(Target::Obj(card)) = chosen.first().copied() {
            if game.obj(card).zone == Zone::Graveyard {
                put_onto_battlefield(game, d, card, p);
                if d.stopped() {
                    return None;
                }
            }
        }
    }
    Some(())
}

/// Chooses an opponent; controller and that opponent each choose and sacrifice a creature, and each player who
/// sacrificed one draws two cards.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let ctrl = cx.controller();
    let opps: Vec<Seat> =
        (1..game.seats()).map(|k| (ctrl + k) % game.seats()).filter(|&p| !game.player(p).lost).collect();
    if opps.is_empty() {
        return Some(());
    }
    let opp = loop {
        match ask(game, d, ctrl, &Query::Target { players: opps.clone(), objs: Vec::new(), required: true }) {
            Answer::Player(p) if opps.contains(&p) => break p,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    let rule = item_rule(game, cx.item);
    let mut to_sac: Vec<(Seat, ObjId)> = Vec::new();
    for k in 0..game.seats() {
        let p = (ctrl + k) % game.seats();
        if p != ctrl && p != opp {
            continue;
        }
        let creatures: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&id| game.obj(id).controller == p && game.has_type(id, CardType::Creature))
            .collect();
        if creatures.is_empty() {
            continue;
        }
        let chosen = choose_cards(game, d, p, &creatures, &creatures, 1, 1, &rule)?;
        if let Some(&c) = chosen.first() {
            to_sac.push((p, c));
        }
    }
    let mut to_draw: Vec<Seat> = Vec::new();
    for (p, c) in to_sac {
        if game.obj(c).zone == Zone::Battlefield && !game.obj(c).phased_out {
            sacrifice(game, c);
            to_draw.push(p);
        }
    }
    for p in to_draw {
        draw(game, p, 2);
    }
    Some(())
}
