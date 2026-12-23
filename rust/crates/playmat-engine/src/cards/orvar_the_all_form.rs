//! Orvar, the All-Form: "Changeling. Whenever you cast an instant or sorcery spell, if it targets one or more other
//! permanents you control, create a token that's a copy of one of those permanents."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::condition("OrvarTheAllForm.OrvarTheAllFormCondition", targets_other_controlled),
    Handler::effect("OrvarTheAllForm.OrvarTheAllFormEffect", apply),
];

/// Whether the triggering instant or sorcery spell targets one or more other permanents you control.
fn targets_other_controlled(game: &Game, you: Seat, source: ObjId) -> bool {
    let item = game.checking_item.as_ref().or(game.resolving_item.as_ref());
    let Some(spell) = item.and_then(|i| i.cast_spell) else {
        return false;
    };
    let Some(stack_item) =
        game.stack.iter().rev().find(|i| i.card == spell && i.ability.is_none() && i.delayed.is_none())
    else {
        return false;
    };
    let src_zcc = game.obj(source).zcc;
    stack_item.targets.iter().flatten().any(|t| match *t {
        Target::Obj(o) => {
            let obj = game.obj(o);
            obj.zone == Zone::Battlefield
                && !obj.phased_out
                && obj.controller == you
                && !(o == source && obj.zcc == src_zcc)
        }
        Target::Player(_) => false,
    })
}

/// Chooses another permanent you control targeted by the triggering instant or sorcery spell and creates a token copy
/// of it.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(spell) = cx.item.cast_spell.or_else(|| {
        cx.item.targets.iter().flatten().find_map(|t| match t {
            Target::Obj(o) => Some(*o),
            Target::Player(_) => None,
        })
    }) else {
        return Some(());
    };
    let Some(stack_item) =
        game.stack.iter().rev().find(|i| i.card == spell && i.ability.is_none() && i.delayed.is_none())
    else {
        return Some(());
    };
    let mut candidates: Vec<ObjId> = Vec::new();
    for t in stack_item.targets.iter().flatten() {
        if let Target::Obj(o) = *t {
            let obj = game.obj(o);
            if obj.zone == Zone::Battlefield
                && !obj.phased_out
                && obj.controller == you
                && !(o == cx.source.0 && obj.zcc == cx.source.1)
                && !candidates.contains(&o)
            {
                candidates.push(o);
            }
        }
    }
    if candidates.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(
        game,
        d,
        you,
        &candidates,
        &candidates,
        1,
        1,
        "a permanent you control targeted by that spell",
    )?;
    if let Some(&target) = chosen.first() {
        if game.obj(target).zone == Zone::Battlefield {
            token_copy(game, d, target, you, None);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
