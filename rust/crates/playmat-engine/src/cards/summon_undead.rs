//! Summon Undead: "You may mill three cards. Then return a creature card from your graveyard to the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SummonUndead.SummonUndeadEffect", apply)];

/// Optionally mills three cards, then returns a chosen creature card from the controller's graveyard to the
/// battlefield.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    if choose_use(game, d, you, "Mill three cards?")? {
        cx.run(game, d, &[EffectDef::MillCardsControllerEffect { amount: Amount::Fixed(3) }]);
        if d.stopped() {
            return None;
        }
    }
    let gy = game.player(you).graveyard.clone();
    let creatures: Vec<ObjId> = gy.iter().copied().filter(|&c| game.has_type(c, CardType::Creature)).collect();
    if creatures.is_empty() {
        return Some(());
    }
    let picked = choose_cards(game, d, you, &gy, &creatures, 1, 1, "creature card from your graveyard")?;
    let Some(&card) = picked.first() else { return Some(()) };
    if game.obj(card).zone == Zone::Graveyard && !put_cards(game, d, you, &[card], crate::card::PutCards::Battlefield) {
        return None;
    }
    Some(())
}
