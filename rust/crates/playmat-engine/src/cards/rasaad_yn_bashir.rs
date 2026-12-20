//! Rasaad yn Bashir: "Whenever Rasaad yn Bashir attacks, if you have the initiative, double the toughness of each
//! creature you control until end of turn."

use super::*;
use crate::state::Boost;

pub const HANDLERS: &[Handler] = &[Handler::effect("RasaadYnBashir.RasaadYnBashirEffect", apply)];

/// Adds +0/+toughness until end of turn to each creature the controller controls whose toughness is nonzero.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| game.obj(p).controller == you && game.has_type(p, CardType::Creature))
        .collect();
    for p in creatures {
        let toughness = game.power_toughness(p).1;
        if toughness != 0 {
            let zcc = game.obj(p).zcc;
            Arc::make_mut(&mut game.boosts).push(Boost {
                target: p,
                zcc,
                power: 0,
                toughness,
                until_end_of_turn: true,
                until_turn_of: None,
                noncreature_too: false,
                switch: false,
            });
        }
    }
    Some(())
}
