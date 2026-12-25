//! Emberwilde Captain:
//! - "When Emberwilde Captain enters, you become the monarch."
//! - "Whenever an opponent attacks you while you're the monarch, Emberwilde Captain deals damage to that player equal
//!   to the number of cards in their hand."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "EmberwildeCaptain.EmberwildeCaptainTriggeredAbility",
        "new AttacksYouTriggeredAbility(new EmberwildeCaptainEffect(), false)",
        while_monarch,
    ),
    Handler::effect("EmberwildeCaptain.EmberwildeCaptainEffect", deal_hand_damage),
];

fn while_monarch(game: &Game, item: &StackItem) -> bool {
    if game
        .resolving_item
        .as_ref()
        .is_some_and(|r| r.card == item.card && r.ability == item.ability)
    {
        return true;
    }
    game.monarch == Some(item.controller)
}

fn deal_hand_damage(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(attacker) = game.active else {
        return Some(());
    };
    if attacker == cx.controller() {
        return Some(());
    }
    let dmg = game.player(attacker).hand.len() as i32;
    if dmg > 0 {
        deal_damage(game, cx.source_id(), Target::Player(attacker), dmg, false);
    }
    Some(())
}
