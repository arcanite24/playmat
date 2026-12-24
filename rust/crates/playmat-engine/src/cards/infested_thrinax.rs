//! Infested Thrinax: "When Infested Thrinax enters the battlefield, until end of turn, whenever a nontoken creature you
//! control dies, create a number of 1/1 green Saproling creature tokens equal to that creature's power."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "InfestedThrinax.InfestedThrinaxTriggeredAbility",
        "new DiesCreatureTriggeredAbility(new InfestedThrinaxEffect(), false, StaticFilters.FILTER_CONTROLLED_CREATURE_NON_TOKEN)",
        any_batch,
    ),
    Handler::effect("InfestedThrinax.InfestedThrinaxEffect", spawn_saprolings)
        .tokens(&["SaprolingToken"]),
];

fn spawn_saprolings(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some((died, _)) = cx.item.died else {
        return Some(());
    };
    let power = game.obj(died).power_lki.unwrap_or(0);
    if power > 0 {
        if let Some(token) = cx.tokens.first() {
            cx.create_tokens(game, d, token, power);
        }
    }
    Some(())
}
