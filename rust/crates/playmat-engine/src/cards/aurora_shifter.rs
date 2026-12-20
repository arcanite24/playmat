//! Aurora Shifter: "Whenever Aurora Shifter deals combat damage to a player, you get that many {E}. At the beginning
//! of combat on your turn, you may pay {E}{E}. When you do, Aurora Shifter becomes a copy of another target creature
//! you control, except it has this ability and \"Whenever this creature deals combat damage to a player, you get that
//! many {E}.\""

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AuroraShifter.AuroraShifterCopyEffect", apply)];

/// Makes Aurora Shifter become a copy of another target creature you control while keeping its own two abilities
/// (`AuroraShifterCopyApplier`).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(of) = cx.obj(0) else { return Some(()) };
    if !cx.source_on_battlefield(game) || game.obj(of).zone != Zone::Battlefield {
        return Some(());
    }
    let src = cx.source_id();
    let original = game.obj(src).printed_def.clone().unwrap_or_else(|| game.obj(src).def.clone());
    let mut copy = (*game.obj(of).copiable()).clone();
    copy.abilities.extend(original.abilities.iter().cloned());
    let copy = Arc::new(copy);
    let o = game.obj_mut(src);
    if o.printed_def.is_none() {
        o.printed_def = Some(original);
    }
    o.copied_def = Some(copy.clone());
    o.def = copy;
    Some(())
}
