//! Soulfire Eruption: "Choose any number of target creatures, planeswalkers, and/or players. For each of them, exile
//! the top card of your library, then Soulfire Eruption deals damage equal to that card's mana value to that permanent
//! or player. You may play the exiled cards until the end of your next turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SoulfireEruption.SoulfireEruptionEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let until = if game.active == Some(you) { game.turn + game.seats() as u32 } else { game.turn + 1 };
    let mut seen = Vec::new();
    for &t in cx.legal.iter().flatten() {
        if seen.contains(&t) {
            continue;
        }
        seen.push(t);
        if let Target::Obj(id) = t {
            if game.obj(id).zone != Zone::Battlefield || game.obj(id).phased_out {
                continue;
            }
        }
        let Some(card) = game.player(you).library.first().copied() else { continue };
        game.move_to(card, Zone::Exile);
        if game.obj(card).zone != Zone::Exile {
            continue;
        }
        let mv = game.obj(card).def.mana_value() as i32;
        let o = game.obj_mut(card);
        o.may_play = Some((you, until));
        o.may_play_end_step = false;
        o.may_play_while = None;
        if mv > 0 {
            deal_damage(game, cx.source_id(), t, mv, false);
        }
    }
    Some(())
}
