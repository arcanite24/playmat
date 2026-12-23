//! Body Double: "You may have Body Double enter the battlefield as a copy of any creature card in a graveyard."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BodyDouble.BodyDoubleCopyEffect", apply)];

/// Optionally has Body Double enter as a copy of any creature card in any graveyard (not targeting).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let possible: Vec<ObjId> = game
        .players
        .iter()
        .flat_map(|p| p.graveyard.iter().copied())
        .filter(|&c| game.has_type(c, CardType::Creature))
        .collect();
    if possible.is_empty() {
        return Some(());
    }
    let copy_from = if possible.len() == 1 && !game.player(you).auto_target_off {
        possible[0]
    } else {
        let q = Query::Cards { objs: possible.clone(), required: true };
        loop {
            match ask(game, d, you, &q) {
                Answer::Obj(o) if possible.contains(&o) => break o,
                Answer::Obj(_) => {}
                Answer::Stop => return None,
                _ => {}
            }
            if d.stopped() {
                return None;
            }
        }
    };
    let copy = game.obj(copy_from).copiable();
    let o = game.obj_mut(src);
    if o.printed_def.is_none() {
        o.printed_def = Some(o.def.clone());
    }
    o.copied_def = Some(copy.clone());
    o.def = copy;
    Some(())
}
