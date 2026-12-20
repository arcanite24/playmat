//! Rona, Herald of Invasion // Rona, Tolarian Obliterator: "Whenever a source deals damage to Rona, Tolarian
//! Obliterator, that source's controller exiles a card from their hand at random. If it's a land card, you may put
//! it onto the battlefield under your control. Otherwise, you may cast it without paying its mana cost."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "RonaHeraldOfInvasion.RonaTolarianObliteratorTriggeredAbility",
        "new SourceDealsDamageToThisTriggeredAbility(new RonaTolarianObliteratorEffect())",
        any,
    ),
    Handler::effect("RonaHeraldOfInvasion.RonaTolarianObliteratorEffect", apply),
];

/// Base trigger (`DAMAGED_PERMANENT` to this, player target pointer set to source's controller) handles all filtering.
fn any(_: &Game, _: &StackItem) -> bool {
    true
}

/// That source's controller exiles a card from their hand at random. If it's a land card, you may put it onto the
/// battlefield under your control; otherwise, you may cast it without paying its mana cost.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(player) = cx.player(0) else { return Some(()) };
    let len = game.player(player).hand.len();
    if len == 0 {
        return Some(());
    }
    let idx = game.rng.next_int_bound(len as i32) as usize;
    let card = game.player(player).hand[idx];
    game.move_to(card, Zone::Exile);
    if !game.has_type(card, CardType::Land) {
        let free_cast = EffectDef::MayCastTargetCardEffect { any_mana: false, free: true, then_exile: false };
        cx.run_on(game, d, &[free_cast], vec![Target::Obj(card)]);
        return if d.stopped() { None } else { Some(()) };
    }
    let msg = format!("Put {} onto the battlefield?", game.obj(card).name());
    if choose_use(game, d, you, &msg)? {
        enter_battlefield(game, d, card, you, false);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
