//! Dimir Doppelganger: "{1}{U}{B}: Exile target creature card from a graveyard. Dimir Doppelganger becomes a copy of that card, except it has this ability."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DimirDoppelganger.DimirDoppelgangerEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let Some(card) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    let src = cx.source_id();
    let old = game.obj(src).def.clone();
    let saved_ability = cx
        .item
        .ability
        .and_then(|(i, _)| old.abilities.get(i).cloned());
    let mut new_def = (*game.obj(card).def).clone();
    if let Some(ab) = saved_ability {
        new_def.abilities.push(ab);
    }
    let new_def = Arc::new(new_def);
    game.move_to(card, Zone::Exile);
    for t in Arc::make_mut(&mut game.stack).iter_mut().chain(game.pending.iter_mut()) {
        if t.card == src && t.ability.is_some() && t.def.is_none() {
            t.def = Some(old.clone());
        }
    }
    let ob = game.obj_mut(src);
    ob.copied_def = Some(new_def.clone());
    ob.def = new_def;
    Some(())
}
