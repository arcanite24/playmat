//! Maarika, Brutal Gladiator: "Whenever Maarika deals damage to a creature, if that creature was dealt excess
//! damage this turn, that creature's controller sacrifices a noncreature, nonland permanent."

use super::*;
use crate::card::{Amount, Filter, Pred};

pub const HANDLERS: &[Handler] = &[
    Handler::predicate(
        "MaarikaBrutalGladiator.MaarikaBrutalGladiatorWatcher.checkPermanent",
        dealt_excess_this_turn,
    ),
    Handler::effect("MaarikaBrutalGladiator.MaarikaBrutalGladiatorEffect", apply),
];

fn dealt_excess_this_turn(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let zcc = game.obj(id).zcc;
    game.watch
        .damage
        .iter()
        .any(|d| d.to == Target::Obj(id) && d.to_zcc == zcc && d.excess >= 1)
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(perm) = cx.obj(0) else { return Some(()) };
    let ctrl = game.obj(perm).controller;
    let sac = EffectDef::SacrificeEffect {
        filter: Filter(vec![
            Pred::Not { p: Box::new(Pred::Type { t: CardType::Land }) },
            Pred::Not { p: Box::new(Pred::Type { t: CardType::Creature }) },
        ]),
        amount: Amount::Fixed(1),
    };
    cx.run_on(game, d, &[sac], vec![Target::Player(ctrl)]);
    (!d.stopped()).then_some(())
}
