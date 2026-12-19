//! Elvish Branchbender: "{T}: Until end of turn, target Forest becomes an X/X Treefolk creature in addition to its
//! other types, where X is the number of Elves you control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ElvishBranchbender.ElvishBranchbenderEffect", apply)];

/// Animates the targeted Forest as an X/X Treefolk creature in addition to its other types until end of turn, where X
/// is the number of Elves the controller controls.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(forest) = cx.obj(0) else { return Some(()) };
    if game.obj(forest).zone != Zone::Battlefield {
        return Some(());
    }
    let you = cx.controller();
    let x = game
        .battlefield
        .iter()
        .filter(|&&id| !game.obj(id).phased_out && game.obj(id).controller == you && game.has_subtype(id, "Elf"))
        .count() as i32;
    let old = game.obj(forest).def.clone();
    let mut def = (*old).clone();
    if !def.types.contains(&CardType::Creature) {
        def.types.push(CardType::Creature);
    }
    if !def.subtypes.iter().any(|s| s == "Treefolk") {
        def.subtypes.push("Treefolk".into());
    }
    def.remove_pt_cda();
    let (zcc, at) = (game.obj(forest).zcc, game.timestamp());
    game.base_pt_until_eot.push((forest, zcc, x, x, at));
    let ob = game.obj_mut(forest);
    if ob.until_end_of_turn_def.is_none() {
        ob.until_end_of_turn_def = Some(old);
    }
    ob.def = Arc::new(def);
    Some(())
}
