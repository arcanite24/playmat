//! Urza's Science Fair Project: "{2}: Roll a six-sided die. Urza's Science Fair Project gets the indicated result.
//! 1 - It gets -2/-2 until end of turn. 2 - Prevent all combat damage it would deal this turn. 3 - It gains vigilance
//! until end of turn. 4 - It gains first strike until end of turn. 5 - It gains flying until end of turn. 6 - It gets
//! +2/+2 until end of turn."

use super::*;
use crate::state::{Boost, Grant};

pub const HANDLERS: &[Handler] =
    &[Handler::effect("UrzasScienceFairProject.UrzasScienceFairProjectEffect", apply)];

/// Rolls a d6 and applies the matching until-end-of-turn effect to this permanent if it is still on the battlefield.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let roll = roll_die(game, you, 6, src);
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let zcc = cx.source.1;
    match roll {
        1 => {
            Arc::make_mut(&mut game.boosts).push(Boost {
                target: src,
                zcc,
                power: -2,
                toughness: -2,
                until_end_of_turn: true,
                until_turn_of: None,
                noncreature_too: false,
                switch: false,
            });
        }
        2 => {
            let turn = game.turn;
            game.prevent_combat_from.retain(|(_, _, t)| *t == turn);
            game.prevent_combat_from.push((src, zcc, turn));
        }
        3 => {
            Arc::make_mut(&mut game.grants).push(Grant {
                target: src,
                zcc,
                ability: AbilityDef::VigilanceAbility,
                until_end_of_turn: true,
                until_turn_of: None,
            });
        }
        4 => {
            Arc::make_mut(&mut game.grants).push(Grant {
                target: src,
                zcc,
                ability: AbilityDef::FirstStrikeAbility,
                until_end_of_turn: true,
                until_turn_of: None,
            });
        }
        5 => {
            Arc::make_mut(&mut game.grants).push(Grant {
                target: src,
                zcc,
                ability: AbilityDef::FlyingAbility,
                until_end_of_turn: true,
                until_turn_of: None,
            });
        }
        6 => {
            Arc::make_mut(&mut game.boosts).push(Boost {
                target: src,
                zcc,
                power: 2,
                toughness: 2,
                until_end_of_turn: true,
                until_turn_of: None,
                noncreature_too: false,
                switch: false,
            });
        }
        _ => {}
    }
    Some(())
}
