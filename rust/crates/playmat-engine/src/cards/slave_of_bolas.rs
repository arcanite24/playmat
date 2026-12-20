//! Slave of Bolas: "Gain control of target creature. Untap that creature. It gains haste until end of turn.
//! Sacrifice it at the beginning of the next end step."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SlaveOfBolas.SlaveOfBolasEffect", apply)];

/// Sets up a delayed trigger at the beginning of the next end step to sacrifice the target creature (if you still
/// control it).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(perm) = cx.obj(0) else { return Some(()) };
    if game.obj(perm).zone != Zone::Battlefield {
        return Some(());
    }
    let zcc = game.obj(perm).zcc;
    let delayed = crate::state::Delayed {
        rule: "At the beginning of the next end step, sacrifice this.".into(),
        sacrifice: vec![(perm, zcc)],
        warp_exile: Vec::new(),
        effects: Vec::new(),
        source_zcc: cx.source.1,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_next_end_step
        .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), cx.controller()) });
    Some(())
}
