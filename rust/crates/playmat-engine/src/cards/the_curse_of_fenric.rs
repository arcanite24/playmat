//! The Curse of Fenric: "I - For each player, destroy up to one target creature that player controls. For each
//! creature destroyed this way, its controller creates a 3/3 green Mutant creature token with deathtouch."

use super::*;
use crate::card::Amount;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("TheCurseOfFenric.TheCurseOfFenricDestroyEffect", apply).tokens(&["Mutant33DeathtouchToken"]),
];

/// Destroys each targeted creature across all player target groups, then creates a 3/3 green Mutant token with
/// deathtouch for the controller of each creature destroyed this way.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(token) = cx.tokens.first() else {
        return Some(());
    };
    let mut controllers: Vec<Seat> = Vec::new();
    for group in cx.legal {
        let Some(&Target::Obj(target)) = group.iter().find(|t| matches!(t, Target::Obj(_))) else {
            continue;
        };
        if game.obj(target).zone != Zone::Battlefield {
            continue;
        }
        let ctrl = game.obj(target).controller;
        destroy(game, target);
        if game.obj(target).zone != Zone::Battlefield {
            controllers.push(ctrl);
        }
    }
    let effect = EffectDef::CreateTokenEffect {
        token: token.clone(),
        amount: Amount::Fixed(1),
        tapped_and_attacking: false,
        tapped: false,
        attacking: false,
        sacrifice_at_end_of_combat: false,
        sacrifice_at_next_end_step: false,
        haste_until_end_of_turn: false,
        also: None,
        additional_tokens: Vec::new(),
        attach_source: None,
    };
    for ctrl in controllers {
        cx.run_as(game, d, std::slice::from_ref(&effect), ctrl);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
