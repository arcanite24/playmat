//! Coercive Portal: "Will of the council - At the beginning of your upkeep, starting with you, each player votes for
//! carnage or homage. If carnage gets more votes, sacrifice Coercive Portal and destroy all nonland permanents. If
//! homage gets more votes or the vote is tied, draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CoercivePortal.CoercivePortalEffect", apply)
    .effects(&["new DestroyAllEffect(StaticFilters.FILTER_PERMANENT_NON_LAND)"])];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut voters = Vec::with_capacity(game.seats());
    for i in 0..game.seats() {
        let seat = (you + i) % game.seats();
        if !game.player(seat).lost {
            voters.push(seat);
        }
    }
    let mut carnage = 0i32;
    let mut homage = 0i32;
    for voter in voters {
        let vote_carnage = choose_use(game, d, voter, "Vote for Carnage (sacrifice and destroy)?")?;
        if vote_carnage {
            carnage += 1;
            if log::kept(game) {
                log::inform(game, format!("{} voted for Carnage", log::player(voter)));
            }
        } else {
            homage += 1;
            if log::kept(game) {
                log::inform(game, format!("{} voted for Homage", log::player(voter)));
            }
        }
    }
    if carnage > homage {
        if cx.source_on_battlefield(game) && game.obj(cx.source_id()).controller == you {
            sacrifice(game, cx.source_id());
        }
        cx.run(game, d, &cx.effects[..1]);
    } else {
        draw(game, you, 1);
    }
    Some(())
}
