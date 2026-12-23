//! Communal Brewing: "When Communal Brewing enters, any number of target opponents each draw a card. Put an
//! ingredient counter on Communal Brewing, then put an ingredient counter on it for each card drawn this way."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("CommunalBrewing.CommunalBrewingEffect", apply),
    Handler::replacement(
        "CommunalBrewing.CommunalBrewingCountersEffect",
        &[EventType::EntersBattlefield],
        counters_applies,
        counters_replace,
    ),
];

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

fn counters_applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    let Some(id) = ev.target else { return false };
    if cx.left(game, 1) <= 0 {
        return false;
    }
    matches!(cx.targets.first(), Some((Target::Obj(o), zcc)) if *o == id && game.obj(id).zcc <= zcc + 1)
}

fn counters_replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let Some(id) = ev.target else { return false };
    cx.set_left(game, 0);
    let n = game.obj(cx.source).counter("ingredient");
    if n > 0 {
        add_counters_by(game, id, "+1/+1", n, Some(cx.controller));
    }
    false
}
