//! Guinan, Ancient Advisor: "{1}, {T}: Put a +1/+1 counter on each creature you control that entered this turn. If
//! you put two or more +1/+1 counters on creatures this way, draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GuinanAncientAdvisor.GuinanAncientAdvisorEffect", apply)];

/// Puts a +1/+1 counter on each creature you control that entered this turn; if two or more counters were added this
/// way, draws a card.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let turn = game.turn;
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| {
            let ob = game.obj(o);
            ob.controller == you && ob.entered_turn == turn && game.has_type(o, CardType::Creature)
        })
        .collect();
    let mut added = 0i32;
    for p in creatures {
        if game.obj(p).zone != Zone::Battlefield {
            continue;
        }
        let before = game.obj(p).counter("+1/+1");
        put_counters(game, p, "+1/+1", 1, you);
        added += game.obj(p).counter("+1/+1") - before;
    }
    if added >= 2 {
        dredge_or_draw(game, d, you, 1);
    }
    Some(())
}
