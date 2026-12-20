//! Manaform Hellkite: "Flying. Whenever you cast a noncreature spell, create an X/X red Dragon Illusion creature token
//! with flying and haste, where X is the amount of mana spent to cast that spell. Exile that token at the beginning
//! of the next end step."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ManaformHellkite.ManaformHellkitEffect", apply)
    .tokens(&["DragonIllusionToken"])];

/// Creates an X/X red Dragon Illusion creature token with flying and haste, where X is the mana spent to cast the
/// triggering spell (`ManaPaidSourceWatcher.getTotalPaid`), and schedules a delayed trigger to exile the created
/// tokens at the beginning of the next end step (`exileTokensCreatedAtNextEndStep`).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell) = cx.item.cast_spell else { return Some(()) };
    let x = game.obj(spell).mana_spent as i32;
    let Some(base_token) = cx.tokens.first() else { return Some(()) };
    let mut token = base_token.clone();
    token.power = x;
    token.toughness = x;
    let before = game.objs.len();
    cx.run_on(game, d, &[token_effect(&token, 1)], Vec::new());
    if d.stopped() {
        return None;
    }
    let made: Vec<(ObjId, u32)> = (before..game.objs.len())
        .map(|i| ObjId(i as u32))
        .filter(|o| game.obj(*o).token && game.obj(*o).zone == Zone::Battlefield)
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
        .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), cx.controller()) });
    Some(())
}
