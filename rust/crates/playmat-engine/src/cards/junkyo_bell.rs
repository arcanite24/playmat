//! Junkyo Bell: "At the beginning of your upkeep, you may have target creature you control get +X/+X until end of
//! turn, where X is the number of creatures you control. If you do, sacrifice that creature at the beginning of the
//! next end step."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("JunkyoBell.JunkyoBellSacrificeEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(creature) = cx.obj(0) else { return Some(()) };
    if game.obj(creature).zone != Zone::Battlefield {
        return Some(());
    }
    let zcc = game.obj(creature).zcc;
    let name = game.obj(creature).name().to_string();
    let delayed = crate::state::Delayed {
        rule: format!("At the beginning of the next end step, sacrifice boosted {name}."),
        sacrifice: vec![(creature, zcc)],
        warp_exile: Vec::new(),
        effects: Vec::new(),
        source_zcc: cx.source.1,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_next_end_step.push(StackItem {
        delayed: Some(Arc::new(delayed)),
        ..StackItem::spell(cx.source_id(), cx.controller())
    });
    Some(())
}
