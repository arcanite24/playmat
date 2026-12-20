//! Lesser Werewolf: "{B}: If this creature's power is 1 or more, it gets -1/-0 until end of turn and put a -0/-1
//! counter on target creature blocking or blocked by this creature. Activate only during the declare blockers step."

use super::*;
use crate::state::Boost;

pub const HANDLERS: &[Handler] = &[Handler::effect("LesserWerewolf.LesserWerewolfEffect", apply)];

/// If the source is still on the battlefield with power 1 or more, gives it -1/-0 until end of turn and puts a -0/-1
/// counter on the target creature.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if !cx.source_on_battlefield(game) || game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let src = cx.source_id();
    if game.power_toughness(src).0 >= 1 {
        Arc::make_mut(&mut game.boosts).push(Boost {
            target: src,
            zcc: cx.source.1,
            power: -1,
            toughness: 0,
            until_end_of_turn: true,
            until_turn_of: None,
            noncreature_too: false,
            switch: false,
        });
        add_counters_by(game, target, "-0/-1", 1, Some(cx.controller()));
    }
    Some(())
}
