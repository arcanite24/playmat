//! Amareth, the Lustrous: "Whenever another permanent you control enters, look at the top card of your library. If it
//! shares a card type with that permanent, you may reveal that card and put it into your hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AmarethTheLustrous.AmarethTheLustrousEffect", apply)];

const ALL_CARD_TYPES: &[CardType] = &[
    CardType::Artifact,
    CardType::Battle,
    CardType::Creature,
    CardType::Enchantment,
    CardType::Instant,
    CardType::Kindred,
    CardType::Land,
    CardType::Planeswalker,
    CardType::Sorcery,
];

fn card_types(game: &Game, id: ObjId) -> Vec<CardType> {
    ALL_CARD_TYPES.iter().copied().filter(|t| game.has_type(id, *t)).collect()
}

/// Looks at the top card of the library; if it shares a card type with the entering permanent, the controller may
/// reveal it and put it into their hand.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(&card) = game.player(you).library.first() else { return Some(()) };
    let source = cx.source_id();
    let zcc = game.obj(source).zcc;
    game.looked_at.push(crate::state::LookedAt { viewer: you, source, zcc, bare: false, cards: vec![card] });
    let Some(entering) = cx.item.entering else { return Some(()) };
    let top_types = card_types(game, card);
    let entering_types = card_types(game, entering);
    if !top_types.iter().any(|t| entering_types.contains(t)) {
        return Some(());
    }
    let message = format!("Reveal {} and put it into your hand?", game.obj(card).name());
    if choose_use(game, d, you, &message)? {
        game.revealed.push(crate::state::Revealed { source, zcc, paren: false, cards: vec![(card, Zone::Library)] });
        game.move_to(card, Zone::Hand);
    }
    Some(())
}
