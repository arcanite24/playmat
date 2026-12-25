//! Curse of Chaos: "Enchant player. Whenever a player attacks enchanted player with one or more creatures, that
//! attacking player may discard a card. If the player does, they draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "CurseOfChaos.CurseOfChaosTriggeredAbility",
        "new EnchantedPlayerAttackedTriggeredAbility(new CurseOfChaosEffect())",
        any_batch,
    ),
    Handler::effect("CurseOfChaos.CurseOfChaosEffect", apply),
];

fn apply(game: &mut Game, d: &mut dyn Decider, _cx: &EffectCx) -> Option<()> {
    let Some(attacker) = game.active else {
        return Some(());
    };
    if game.player(attacker).hand.is_empty() {
        return Some(());
    }
    if choose_use(game, d, attacker, "Discard a card and draw a card?")? {
        let hand = game.player(attacker).hand.clone();
        let chosen = choose_cards(game, d, attacker, &hand, &hand, 1, 1, "card to discard")?;
        if let Some(&card) = chosen.first() {
            discard_card(game, attacker, card);
            draw(game, attacker, 1);
        }
    }
    Some(())
}
