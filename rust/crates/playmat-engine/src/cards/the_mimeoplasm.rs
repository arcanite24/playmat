//! The Mimeoplasm: "As The Mimeoplasm enters the battlefield, you may exile two creature cards from graveyards. If
//! you do, it enters as a copy of one of those cards with a number of additional +1/+1 counters on it equal to the
//! power of the other card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TheMimeoplasm.TheMimeoplasmEffect", apply)];

/// Optionally exiles two creature cards from graveyards, makes The Mimeoplasm enter as a copy of the first, and puts
/// +1/+1 counters on it equal to the second card's power.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let possible: Vec<ObjId> = game
        .players
        .iter()
        .flat_map(|p| p.graveyard.iter().copied())
        .filter(|&c| game.has_type(c, CardType::Creature))
        .collect();
    if possible.len() < 2 {
        return Some(());
    }
    if !choose_use(game, d, you, "Do you want to exile two creature cards from graveyards?")? {
        return Some(());
    }
    let q_copy = Query::Cards { objs: possible.clone(), required: true };
    let card_to_copy = loop {
        match ask(game, d, you, &q_copy) {
            Answer::Obj(o) if possible.contains(&o) => break o,
            Answer::Obj(_) => {}
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    let rest: Vec<ObjId> = possible.into_iter().filter(|&c| c != card_to_copy).collect();
    let q_counters = Query::Cards { objs: rest.clone(), required: true };
    let card_for_counters = loop {
        match ask(game, d, you, &q_counters) {
            Answer::Obj(o) if rest.contains(&o) => break o,
            Answer::Obj(_) => {}
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    let copy_def = game.obj(card_to_copy).copiable();
    let counters = game.obj(card_for_counters).def.power;
    game.move_to(card_to_copy, Zone::Exile);
    game.move_to(card_for_counters, Zone::Exile);
    let o = game.obj_mut(src);
    if o.printed_def.is_none() {
        o.printed_def = Some(o.def.clone());
    }
    o.copied_def = Some(copy_def.clone());
    o.def = copy_def;
    if counters > 0 {
        add_counters_by(game, src, "+1/+1", counters, Some(you));
    }
    Some(())
}
