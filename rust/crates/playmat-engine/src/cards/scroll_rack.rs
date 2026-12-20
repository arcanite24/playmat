//! Scroll Rack: "{1}, {T}: Exile any number of cards from your hand face down. Put that many cards from the top of
//! your library into your hand. Then look at the exiled cards and put them on top of your library in any order."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ScrollRack.ScrollRackEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    let hand = game.player(you).hand.clone();
    let mut amount_exiled = 0usize;
    if !hand.is_empty() {
        let chosen = choose_cards_rounds(game, d, you, &hand, 0, hand.len())?;
        for c in chosen {
            if game.obj(c).zone == Zone::Hand {
                game.move_to(c, Zone::Exile);
                if game.obj(c).zone == Zone::Exile {
                    amount_exiled += 1;
                    let o = game.obj_mut(c);
                    o.face_down = true;
                    o.exiled_face_down = true;
                    o.exiled_with = Some((src, zcc));
                    game.exiled_for_source.push((src, zcc, c));
                }
            }
        }
    }
    if amount_exiled > 0 {
        let top: Vec<ObjId> = game.player(you).library.iter().take(amount_exiled).copied().collect();
        for c in top {
            game.move_to(c, Zone::Hand);
        }
    }
    let exiled: Vec<ObjId> = game
        .exiled_for_source
        .iter()
        .filter(|(s, z, c)| *s == src && *z == zcc && game.obj(*c).zone == Zone::Exile)
        .map(|(_, _, c)| *c)
        .collect();
    if !exiled.is_empty() {
        for &c in &exiled {
            let o = game.obj_mut(c);
            o.face_down = false;
            o.exiled_face_down = false;
        }
        if !put_on_library(game, d, you, &exiled, true, true) {
            return None;
        }
        game.exiled_for_source.retain(|(s, z, c)| !(*s == src && *z == zcc && exiled.contains(c)));
    }
    Some(())
}
