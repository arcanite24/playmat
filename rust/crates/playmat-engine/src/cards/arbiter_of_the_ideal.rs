//! Arbiter of the Ideal: "Inspired: Whenever Arbiter of the Ideal becomes untapped, reveal the top card of your
//! library. If it's an artifact, creature, or land card, you may put it onto the battlefield with a manifestation
//! counter on it. It's an enchantment in addition to its other types."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ArbiterOfTheIdeal.ArbiterOfTheIdealEffect", apply)];

/// Reveal the top card of your library; if it is an artifact, creature, or land card, offer to put it onto the
/// battlefield with a manifestation counter on it and make it an enchantment in addition to its other types.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(&card) = game.player(you).library.first() else { return Some(()) };
    let zcc = game.obj(cx.source_id()).zcc;
    game.revealed.push(crate::state::Revealed {
        source: cx.source_id(),
        zcc,
        paren: false,
        cards: vec![(card, Zone::Library)],
    });
    let ok = game.has_type(card, CardType::Artifact)
        || game.has_type(card, CardType::Creature)
        || game.has_type(card, CardType::Land);
    if !ok {
        return Some(());
    }
    let message = format!("Put {} onto the battlefield?", game.obj(card).name());
    if !choose_use(game, d, you, &message)? {
        return Some(());
    }
    if !put_cards(game, d, you, &[card], crate::card::PutCards::Battlefield) {
        return None;
    }
    if game.obj(card).zone == Zone::Battlefield {
        add_counters_by(game, card, "manifestation", 1, Some(you));
        let e = EffectDef::AddCardTypeTargetEffect {
            types: vec![CardType::Enchantment],
            duration: Duration::WhileOnBattlefield,
        };
        cx.run_on(game, d, &[e], vec![Target::Obj(card)]);
    }
    Some(())
}
