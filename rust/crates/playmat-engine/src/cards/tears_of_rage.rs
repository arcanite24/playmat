//! Tears of Rage: "Attacking creatures you control get +X/+0 until end of turn, where X is the number of attacking
//! creatures. Sacrifice those creatures at the beginning of the next end step."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TearsOfRage.TearsOfRageEffect", apply)];

/// Installs a delayed trigger at the beginning of the next end step to sacrifice the attacking creatures you
/// currently control.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let attacking: Vec<(ObjId, u32)> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| {
            let obj = game.obj(o);
            obj.controller == you
                && game.has_type(o, CardType::Creature)
                && (obj.attacking.is_some() || obj.attacking_pw.is_some())
        })
        .map(|o| (o, game.obj(o).zcc))
        .collect();
    let delayed = Delayed {
        rule: "At the beginning of the next end step, Sacrifice those creatures at the beginning of the next end step.".into(),
        sacrifice: attacking,
        warp_exile: Vec::new(),
        effects: Vec::new(),
        source_zcc: 0,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_next_end_step.push(StackItem {
        delayed: Some(Arc::new(delayed)),
        ..StackItem::spell(cx.source_id(), you)
    });
    Some(())
}
