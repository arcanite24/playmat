//! Golden Argosy: "Whenever Golden Argosy attacks, exile each creature that crewed it this turn. Return them to the
//! battlefield tapped under their owner's control at the beginning of the next end step."

use super::*;
use crate::state::Delayed;

pub const HANDLERS: &[Handler] = &[Handler::effect("GoldenArgosy.GoldenArgosyEffect", apply)];

/// `CrewedVehicleWatcher.getCrewers`: exiles each creature still on the battlefield that crewed this Vehicle this
/// turn, then sets a delayed trigger to return them tapped under their owners' control at the next end step
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let vzcc = cx.source.1;
    let mut crewers: Vec<ObjId> = Vec::new();
    for (v, vz, c, cz) in &game.watch.crewed {
        if *v == src
            && *vz == vzcc
            && game.obj(*c).zone == Zone::Battlefield
            && game.obj(*c).zcc == *cz
            && !crewers.contains(c)
        {
            crewers.push(*c);
        }
    }
    if crewers.is_empty() {
        return Some(());
    }
    for &c in &crewers {
        game.move_to(c, Zone::Exile);
    }
    let fixed: Vec<(ObjId, u32)> = crewers
        .into_iter()
        .filter(|c| game.obj(*c).zone == Zone::Exile && !game.obj(*c).token)
        .map(|c| (c, game.obj(c).zcc))
        .collect();
    let delayed = Delayed {
        rule: "At the beginning of the next end step, return them to the battlefield tapped.".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![EffectDef::ReturnToBattlefieldTargetEffect { your_control: false, tapped: true, counters: None }],
        source_zcc: vzcc,
        fixed,
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_next_end_step.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(src, you) });
    Some(())
}
