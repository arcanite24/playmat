//! Wernog, Rider's Chaplain: "When Wernog enters or leaves the battlefield, each opponent may investigate. Each
//! opponent who doesn't loses 1 life. You investigate X times, where X is one plus the number of opponents who
//! investigated this way."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("WernogRidersChaplain.WernogRidersChaplainEffect", apply).effects(&["new InvestigateEffect()"])];

/// Each opponent may investigate; each who declines loses 1 life. Then the controller investigates one plus the number
/// of opponents who investigated this way.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let opps: Vec<Seat> =
        (1..game.seats()).map(|i| (you + i) % game.seats()).filter(|&p| !game.player(p).lost).collect();
    let mut count = 1usize;
    for opp in opps {
        if choose_use(game, d, opp, "Investigate?")? {
            count += 1;
            cx.run_as(game, d, cx.effects, opp);
            if d.stopped() {
                return None;
            }
        } else {
            lose_life_by(game, opp, 1, Some(src), false);
        }
    }
    for _ in 0..count {
        cx.run(game, d, cx.effects);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
