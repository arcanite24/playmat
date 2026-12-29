//! Tell Me What You See: "Target opponent may have you draw a card. If they don't, they lose 4 life and you surveil 1."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TellMeWhatYouSee.TellMeWhatYouSeeEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opp) = cx.player(0) else { return Some(()) };
    if choose_use(game, d, opp, "Have opponent draw a card? (Otherwise you lose 4 life and they surveil 1.)")? {
        draw(game, you, 1);
    } else {
        lose_life(game, opp, 4);
        cx.run(game, d, &[EffectDef::SurveilEffect { amount: Amount::Fixed(1) }]);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
