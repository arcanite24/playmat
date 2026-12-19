//! Elemental Appeal: "Create a 7/1 red Elemental creature token with trample and haste. Exile it at the beginning of
//! the next end step. If this spell was kicked, that creature gets +7/+0 until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ElementalAppeal.ElementalAppealEffect", apply)
    .tokens(&["RedElementalTrampleHasteToken"])];

/// Creates the Elemental token, schedules it to be exiled at the beginning of the next end step, and boosts it +7/+0
/// until end of turn if the spell was kicked.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(token) = cx.tokens.first() else { return Some(()) };
    let you = cx.controller();
    let before: Vec<ObjId> = game.battlefield.iter().copied().collect();
    cx.create_tokens(game, d, token, 1);
    if d.stopped() {
        return None;
    }
    let made: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|id| game.obj(*id).token && !before.contains(id))
        .collect();
    if made.is_empty() {
        return Some(());
    }
    let fixed: Vec<(ObjId, u32)> = made.iter().map(|t| (*t, game.obj(*t).zcc)).collect();
    let delayed = Delayed {
        rule: "At the beginning of the next end step, exile those tokens.".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![EffectDef::ExileTargetEffect],
        source_zcc: cx.source.1,
        fixed,
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_next_end_step
        .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), you) });
    if cx.item.kicked {
        for t in made {
            if game.obj(t).zone == Zone::Battlefield {
                boost(game, t, 7, 0, Duration::EndOfTurn);
            }
        }
    }
    Some(())
}
