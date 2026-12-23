//! Mystic Remora: "Cumulative upkeep {1}. Whenever an opponent casts a noncreature spell, you may draw a card unless
//! that player pays {4}."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "MysticRemora.MysticRemoraTriggeredAbility",
        "new SpellCastOpponentTriggeredAbility(Zone.BATTLEFIELD, new MysticRemoraEffect(), StaticFilters.FILTER_SPELL_A_NON_CREATURE, false, SetTargetPointer.PLAYER)",
        any_batch,
    ),
    Handler::effect("MysticRemora.MysticRemoraEffect", apply),
];

/// Asks the controller if they want to draw a card; if so, lets the opponent pay `{4}` to prevent the draw.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opp) = cx.player(0) else { return Some(()) };
    if !choose_use(game, d, you, "Draw a card (Mystic Remora)?")? {
        return Some(());
    }
    let cost = ManaCost::parse("{4}").ok()?;
    let msg = format!("Pay {{4}} to prevent {} from drawing a card?", log::player(you));
    if choose_use(game, d, opp, &msg)? && pay_mana(game, d, opp, &cost) {
        return Some(());
    }
    if d.stopped() {
        return None;
    }
    dredge_or_draw(game, d, you, 1);
    Some(())
}
