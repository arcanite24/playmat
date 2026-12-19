//! Killer Instinct: "At the beginning of your upkeep, reveal the top card of your library. If it's a creature card,
//! put it onto the battlefield. That creature gains haste until end of turn. Sacrifice it at the beginning of the next
//! end step."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("KillerInstinct.KillerInstinctEffect", apply)];

/// Reveals the top card of the controller's library; if it is a creature card, puts it onto the battlefield, grants it
/// haste until end of turn, and schedules it to be sacrificed at the beginning of the next end step.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let you = cx.controller();
    let (src, zcc) = cx.source;
    let Some(card) = game.player(you).library.first().copied() else {
        return Some(());
    };
    game.revealed.push(crate::state::Revealed {
        source: src,
        zcc,
        paren: false,
        cards: vec![(card, Zone::Library)],
    });
    if game.has_type(card, CardType::Creature) {
        if !put_cards(game, d, you, &[card], crate::card::PutCards::Battlefield) {
            return None;
        }
        if game.obj(card).zone == Zone::Battlefield {
            grant(game, card, &AbilityDef::HasteAbility);
            let perm_zcc = game.obj(card).zcc;
            let delayed = Delayed {
                rule: "At the beginning of the next end step, Sacrifice it at the beginning of the next end step."
                    .into(),
                sacrifice: vec![(card, perm_zcc)],
                warp_exile: Vec::new(),
                effects: Vec::new(),
                source_zcc: zcc,
                fixed: Vec::new(),
                return_tapped: Vec::new(),
                targets: Vec::new(),
                condition: None,
            };
            game.at_next_end_step.push(StackItem {
                delayed: Some(Arc::new(delayed)),
                ..StackItem::spell(src, you)
            });
        }
    }
    Some(())
}
