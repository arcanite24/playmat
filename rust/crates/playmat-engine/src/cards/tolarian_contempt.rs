//! Tolarian Contempt: "At the beginning of your end step, for each opponent, choose up to one target creature they
//! control with a rejection counter on it. That creature's owner puts it on the top or bottom of their library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TolarianContempt.TolarianContemptEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let mut ids: Vec<ObjId> = Vec::new();
    for group in cx.legal {
        for t in group {
            if let Target::Obj(id) = *t {
                if !ids.contains(&id) {
                    ids.push(id);
                }
            }
        }
    }
    for id in ids {
        if game.obj(id).zone != Zone::Battlefield {
            continue;
        }
        let owner = game.obj(id).owner;
        let msg = format!("Put {} on the top or bottom of your library?", game.obj(id).name());
        let top = choose_use(game, d, owner, &msg)?;
        let dest = if top { crate::card::PutCards::TopAny } else { crate::card::PutCards::BottomAny };
        if !put_cards(game, d, owner, &[id], dest) {
            return None;
        }
    }
    Some(())
}
