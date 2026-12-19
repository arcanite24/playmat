//! Haunting Imitation: "Each player reveals the top card of their library. For each creature card revealed this way,
//! create a token that's a copy of that card, except it's 1/1, it's a Spirit in addition to its other types, and it has
//! flying. If no creature cards were revealed this way, return Haunting Imitation to its owner's hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HauntingImitation.HauntingImitationEffect", apply)];

/// Reveals the top card of each player's library; creates 1/1 flying Spirit token copies of creature cards revealed,
/// or returns Haunting Imitation to its owner's hand if none were creature cards.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let source = cx.source_id();
    let zcc = game.obj(source).zcc;
    let seats = game.seats();
    let mut creature_cards = Vec::new();
    for i in 0..seats {
        let seat = (controller + i) % seats;
        if game.player(seat).lost {
            continue;
        }
        let Some(card) = game.player(seat).library.first().copied() else { continue };
        game.revealed.push(crate::state::Revealed {
            source,
            zcc,
            paren: false,
            cards: vec![(card, Zone::Library)],
        });
        if game.has_type(card, CardType::Creature) {
            creature_cards.push(card);
        }
    }
    if creature_cards.is_empty() {
        if game.obj(source).zcc == cx.source.1 {
            game.move_to(source, Zone::Hand);
        }
        return Some(());
    }
    for card in creature_cards {
        token_copy_modified(game, d, card, controller, 1, &|def| {
            def.remove_pt_cda();
            def.power = 1;
            def.toughness = 1;
            if !def.subtypes.iter().any(|s| s == "Spirit") {
                def.subtypes.push("Spirit".into());
            }
            def.abilities.push(AbilityDef::FlyingAbility);
        });
    }
    Some(())
}
