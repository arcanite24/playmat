//! Decree of Pain: "Destroy all creatures. They can't be regenerated. Draw a card for each creature destroyed this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DecreeOfPain.DecreeOfPainEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let mut destroyed = 0usize;
    for p in game.battlefield.iter().copied().collect::<Vec<_>>() {
        if game.obj(p).zone != Zone::Battlefield || game.obj(p).phased_out || !game.has_type(p, CardType::Creature) {
            continue;
        }
        destroy_with(game, p, false);
        if game.obj(p).zone != Zone::Battlefield {
            destroyed += 1;
        }
    }
    if destroyed > 0 {
        dredge_or_draw(game, d, cx.controller(), destroyed);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
