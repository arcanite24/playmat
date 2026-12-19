//! Pyretic Charge: "Discard your hand, then draw four cards. For each card discarded this way, creatures you control
//! get +1/+0 until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PyreticCharge.PyreticChargeEffect", apply)];

/// Discards the controller's hand, draws four cards, and gives creatures they control +1/+0 per discarded card.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let count = game.player(you).hand.len() as i32;
    if count > 0 {
        discard(game, d, you, count);
        if d.stopped() {
            return None;
        }
    }
    draw(game, you, 4);
    for id in game.battlefield.iter().copied().collect::<Vec<_>>() {
        let o = game.obj(id);
        if o.controller == you && !o.phased_out && game.has_type(id, CardType::Creature) {
            boost(game, id, count, 0, Duration::EndOfTurn);
        }
    }
    Some(())
}
