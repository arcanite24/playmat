//! Venser, Fervent Forger: "Create two tokens that are copies of target permanent an opponent controls. They gain
//! haste. At the beginning of the next end step, sacrifice them."

use super::*;
use crate::state::Delayed;

pub const HANDLERS: &[Handler] = &[Handler::effect("VenserFerventForger.VenserFerventForgerEffect", apply)
    .effects(&["new CreateTokenCopyTargetEffect(null, null, false, 2)"])];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let before: Vec<ObjId> = game.battlefield.to_vec();
    cx.run(game, d, &cx.effects[..1]);
    if d.stopped() {
        return None;
    }
    let created: Vec<(ObjId, u32)> = game
        .battlefield
        .iter()
        .copied()
        .filter(|id| !before.contains(id) && game.obj(*id).token)
        .map(|id| (id, game.obj(id).zcc))
        .collect();
    for &(id, _zcc) in &created {
        grant(game, id, &AbilityDef::HasteAbility);
    }
    if !created.is_empty() {
        let delayed = Delayed {
            rule: "At the beginning of the next end step, sacrifice the token copies.".into(),
            sacrifice: created,
            warp_exile: Vec::new(),
            effects: Vec::new(),
            source_zcc: 0,
            fixed: Vec::new(),
            return_tapped: Vec::new(),
            targets: Vec::new(),
            condition: None,
        };
        game.at_next_end_step
            .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), cx.controller()) });
    }
    Some(())
}
