//! Elemental Mastery: "Enchant creature. Enchanted creature has '{T}: Create X 1/1 red Elemental creature tokens
//! with haste, where X is this creature's power. Exile them at the beginning of the next end step.'"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ElementalMastery.ElementalMasteryEffect", apply)
    .tokens(&["Elemental11HasteToken"])];

/// Creates 1/1 red Elemental tokens with haste equal to the source creature's power and schedules a delayed trigger
/// to exile them at the beginning of the next end step.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    if game.obj(src).zone != Zone::Battlefield {
        return Some(());
    }
    let power = game.power_toughness(src).0;
    if power <= 0 {
        return Some(());
    }
    let before = game.objs.len();
    cx.create_tokens(game, d, cx.tokens.first()?, power);
    if d.stopped() {
        return None;
    }
    let made: Vec<(ObjId, u32)> = (before..game.objs.len())
        .map(|i| ObjId(i as u32))
        .filter(|&o| game.obj(o).token && game.obj(o).zone == Zone::Battlefield)
        .map(|o| (o, game.obj(o).zcc))
        .collect();
    let delayed = crate::state::Delayed {
        rule: "At the beginning of the next end step, exile those tokens.".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![EffectDef::ExileTargetEffect],
        source_zcc: cx.source.1,
        fixed: made,
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_next_end_step
        .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(src, cx.controller()) });
    Some(())
}
