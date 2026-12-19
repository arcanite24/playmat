//! Vesuvan Duplimancy: "Whenever you cast a spell that targets only a single artifact or creature you control, create
//! a token that's a copy of that artifact or creature, except it's not legendary."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("VesuvanDuplimancy.VesuvanDuplimancyEffect", apply)];

/// Finds the single permanent targeted by the spell that triggered this ability and creates a nonlegendary token copy
/// of it under your control.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell) = cx.item.cast_spell else { return Some(()) };
    let target = game
        .stack
        .iter()
        .rev()
        .find(|i| i.card == spell && i.ability.is_none() && i.delayed.is_none())
        .and_then(|i| {
            i.targets.iter().flatten().find_map(|t| match t {
                Target::Obj(o) => Some(*o),
                Target::Player(_) => None,
            })
        });
    let Some(target) = target else { return Some(()) };
    token_copy_modified(game, d, target, cx.controller(), 1, &|def: &mut CardDef| {
        def.supertypes.retain(|s| s != "LEGENDARY");
    });
    if d.stopped() {
        return None;
    }
    Some(())
}
