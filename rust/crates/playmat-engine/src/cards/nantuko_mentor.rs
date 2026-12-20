//! Nantuko Mentor: "{2}{G}, {T}: Target creature gets +X/+X until end of turn, where X is that creature's power."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("NantukoMentor.NantukoMentorEffect", apply)];

/// Gives the targeted creature +X/+X until end of turn, where X is its current power.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let power = game.power_toughness(target).0;
    boost(game, target, power, power, Duration::EndOfTurn);
    Some(())
}
