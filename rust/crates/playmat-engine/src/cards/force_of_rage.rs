//! Force of Rage: "If it's not your turn, you may exile a red card from your hand rather than pay this spell's mana
//! cost. Create two 3/1 red Elemental creature tokens with trample and haste. Sacrifice those tokens at the
//! beginning of your next upkeep."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ForceOfRage.ForceOfRageEffect", apply)
    .tokens(&["Elemental31TrampleHasteToken"])];

/// Creates two 3/1 red Elemental creature tokens with trample and haste and schedules a delayed trigger to sacrifice
/// them at the beginning of the controller's next upkeep.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(token) = cx.tokens.first() else { return Some(()) };
    let before = game.objs.len();
    cx.create_tokens(game, d, token, 2);
    if d.stopped() {
        return None;
    }
    let created: Vec<(ObjId, u32)> = (before..game.objs.len())
        .map(|i| ObjId(i as u32))
        .filter(|o| game.obj(*o).token && game.obj(*o).zone == Zone::Battlefield)
        .map(|o| (o, game.obj(o).zcc))
        .collect();
    let delayed = Delayed {
        rule: "At the beginning of your next upkeep, sacrifice those tokens.".into(),
        sacrifice: created,
        warp_exile: Vec::new(),
        effects: Vec::new(),
        source_zcc: cx.source.1,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_first_upkeep.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), you) });
    Some(())
}
