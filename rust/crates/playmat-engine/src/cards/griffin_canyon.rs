//! Griffin Canyon: "{T}: Add {C}. {T}: Untap target Griffin. If it's a creature, it gets +1/+1 until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GriffinCanyon.GriffinCanyonEffect", apply)];

/// Untaps the targeted Griffin; if it is a creature, gives it +1/+1 until end of turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0).filter(|&o| game.obj(o).zone == Zone::Battlefield) else {
        return Some(());
    };
    untap_permanent(game, target);
    if game.has_type(target, CardType::Creature) {
        let zcc = game.obj(target).zcc;
        Arc::make_mut(&mut game.boosts).push(crate::state::Boost {
            target,
            zcc,
            power: 1,
            toughness: 1,
            until_end_of_turn: true,
            until_turn_of: None,
            noncreature_too: false,
            switch: false,
        });
    }
    Some(())
}
