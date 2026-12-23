//! Brimaz, Blight of Oreskos: "Whenever you cast a Phyrexian creature or artifact creature spell, incubate X, where X
//! is that spell's mana value. At the beginning of each end step, if a Phyrexian died under your control this turn,
//! proliferate."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("BrimazBlightOfOreskos.BrimazBlightOfOreskosEffect", apply).tokens(&["IncubatorToken"]),
    Handler::condition("BrimazBlightOfOreskos.BrimazBlightOfOreskosCondition", phyrexian_died),
];

/// True if a Phyrexian died under `you`'s control this turn.
fn phyrexian_died(game: &Game, you: Seat, _source: ObjId) -> bool {
    game.watch
        .left_battlefield
        .iter()
        .any(|l| l.died && l.controller == you && l.subtypes.iter().any(|s| s == "Phyrexian"))
}

/// Incubates X, where X is the triggering spell's mana value.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell) = cx.item.cast_spell else { return Some(()) };
    let mv = game
        .watch
        .spells
        .iter()
        .rev()
        .find(|w| w.card == spell)
        .map(|w| w.mv)
        .unwrap_or_else(|| game.obj(spell).def.mana_value() as i32);
    let Some(token) = cx.tokens.first() else { return Some(()) };
    let e = EffectDef::IncubateEffect { amount: mv, token: token.clone() };
    cx.run(game, d, &[e]);
    if d.stopped() {
        return None;
    }
    Some(())
}
