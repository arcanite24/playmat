//! Krang & Shredder: "Whenever Krang & Shredder enter or attack, each opponent exiles cards from the top of their
//! library until they exile a nonland card. Disappear -- At the beginning of your end step, if a permanent left the
//! battlefield under your control this turn, you may cast a card exiled with Krang & Shredder without paying its
//! mana cost."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("KrangAndShredder.KrangAndShredderExileEffect", exile_until_nonland),
    Handler::effect("KrangAndShredder.KrangAndShredderCastEffect", cast_exiled_free),
];

fn exile_until_nonland(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    let seats = game.seats();
    for offset in 1..seats {
        let opp = (you + offset) % seats;
        if game.player(opp).lost {
            continue;
        }
        let lib: Vec<ObjId> = game.player(opp).library.clone();
        for card in lib {
            let is_land = game.has_type(card, CardType::Land);
            game.move_to(card, Zone::Exile);
            if game.obj(card).zone == Zone::Exile {
                game.obj_mut(card).exiled_with = Some((src, zcc));
                game.exiled_for_source.push((src, zcc, card));
            }
            if !is_land {
                break;
            }
        }
    }
    Some(())
}

fn cast_exiled_free(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    let cands: Vec<ObjId> = game
        .exiled_for_source
        .iter()
        .copied()
        .filter_map(|(s, z, c)| {
            if s == src
                && z == zcc
                && game.obj(c).zone == Zone::Exile
                && !game.obj(c).def.is(CardType::Land)
            {
                Some(c)
            } else {
                None
            }
        })
        .collect();
    if cands.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &cands, &cands, 0, 1, "card exiled with Krang & Shredder to cast")?;
    if let Some(&card) = chosen.first() {
        if game.obj(card).zone == Zone::Exile {
            cast_free_face(game, d, you, card);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
