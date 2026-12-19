//! Inquisitor's Snare: "Prevent all damage target attacking or blocking creature would deal this turn. If that
//! creature is black or red, destroy it."

use super::*;
use crate::card::{Filter, Pred};

pub const HANDLERS: &[Handler] = &[Handler::effect("InquisitorsSnare.InquisitorsSnareEffect", apply)];

/// Prevents all damage the target creature would deal this turn, then destroys it (allowing regeneration) if it is
/// black or red.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let filter = Filter(vec![
        Pred::Type { t: CardType::Creature },
        Pred::Not { x: Box::new(Pred::Another) },
    ]);
    game.eot_effects.push((
        EffectDef::PreventAllDamageByAllPermanentsEffect { filter: Some(filter), combat_only: false },
        cx.controller(),
        target,
    ));
    let colors = game.colors(target);
    if colors.contains(&Color::B) || colors.contains(&Color::R) {
        destroy(game, target);
    }
    Some(())
}
