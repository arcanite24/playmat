//! Sentry Oak: "At the beginning of combat on your turn, you may clash with an opponent. If you win, Sentry Oak gets
//! +2/+0 and loses defender until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SentryOak.SentryOakEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if cx.source_on_battlefield(game) {
        let src = cx.source_id();
        let turn = game.turn;
        boost(game, src, 2, 0, Duration::EndOfTurn);
        game.lost_until_eot.retain(|(_, _, _, t)| *t == turn);
        game.lost_until_eot.push((src, cx.source.1, AbilityDef::DefenderAbility, turn));
    }
    Some(())
}
