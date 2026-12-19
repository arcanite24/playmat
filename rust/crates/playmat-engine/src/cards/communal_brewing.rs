//! Communal Brewing: "When Communal Brewing enters, any number of target opponents each draw a card. Put an
//! ingredient counter on Communal Brewing, then put an ingredient counter on it for each card drawn this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CommunalBrewing.CommunalBrewingEffect", apply)];

/// Each targeted opponent draws a card; puts 1 + cards drawn ingredient counters on this permanent if still on the
/// battlefield.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let mut drawn = 0i32;
    if let Some(ts) = cx.legal.first() {
        for t in ts {
            if let Target::Player(p) = *t {
                let before = game.player(p).drawn;
                draw(game, p, 1);
                drawn += game.player(p).drawn.saturating_sub(before) as i32;
            }
        }
    }
    if cx.source_on_battlefield(game) {
        put_counters(game, cx.source_id(), "ingredient", drawn + 1, cx.controller());
    }
    Some(())
}
