//! Cadric, Soul Kindler: "The \"legend rule\" doesn't apply to tokens you control. Whenever another nontoken
//! legendary permanent you control enters, you may pay {1}. If you do, create a token that's a copy of it. That
//! token gains haste. Sacrifice it at the beginning of the next end step."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CadricSoulKindler.CadricSoulKindlerTokenEffect", apply)];

/// Creates a token copy of the entering permanent, grants it haste permanently (Duration.Custom), and schedules
/// sacrificing it at the beginning of the next end step.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(of) = cx.item.entering else { return Some(()) };
    let made = token_copy_modified(game, d, of, you, 1, &|_| {});
    if d.stopped() {
        return None;
    }
    let mut to_sac = Vec::new();
    for id in made {
        if game.obj(id).zone == Zone::Battlefield {
            let zcc = game.obj(id).zcc;
            Arc::make_mut(&mut game.grants).push(crate::state::Grant {
                target: id,
                zcc,
                ability: crate::card::AbilityDef::HasteAbility,
                until_end_of_turn: false,
                until_turn_of: None,
            });
            to_sac.push((id, zcc));
        }
    }
    if !to_sac.is_empty() {
        let delayed = Delayed {
            rule: "At the beginning of the next end step, sacrifice the token copies.".into(),
            sacrifice: to_sac,
            warp_exile: Vec::new(),
            effects: Vec::new(),
            source_zcc: cx.source.1,
            fixed: Vec::new(),
            return_tapped: Vec::new(),
            targets: Vec::new(),
            condition: None,
        };
        game.at_next_end_step.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), you) });
    }
    Some(())
}
