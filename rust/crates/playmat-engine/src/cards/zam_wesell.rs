//! Zam Wesell: "When you cast Zam Wesell, target opponent reveals their hand. You may choose a creature card from it
//! and have Zam Wesell enter the battlefield as a copy of that creature card."
//! In XMage this is implemented as an `EntersBattlefieldAbility` using `ZamWesselEffect` (single `s`, double `l`).

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ZamWesell.ZamWesselEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let opps: Vec<Seat> = (0..game.seats()).filter(|&p| p != you && !game.player(p).lost).collect();
    if opps.is_empty() {
        return Some(());
    }
    let q = Query::Target { players: opps.clone(), objs: Vec::new(), required: true };
    let opp = loop {
        match ask(game, d, you, &q) {
            Answer::Player(p) if opps.contains(&p) => break p,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    let hand = game.player(opp).hand.clone();
    if !hand.is_empty() {
        let matching: Vec<ObjId> =
            hand.iter().copied().filter(|&c| game.has_type(c, CardType::Creature)).collect();
        let chosen = choose_cards(game, d, you, &hand, &matching, 0, 1, "")?;
        if let Some(&card) = chosen.first() {
            let copy = game.obj(card).copiable();
            let src = cx.source_id();
            let o = game.obj_mut(src);
            if o.printed_def.is_none() {
                o.printed_def = Some(o.def.clone());
            }
            o.copied_def = Some(copy.clone());
            o.def = copy;
        }
    }
    Some(())
}
