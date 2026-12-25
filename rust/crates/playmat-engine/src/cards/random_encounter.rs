//! Random Encounter: "Shuffle your library, then mill four cards. Put each creature card milled this way onto the
//! battlefield. They gain haste. At the beginning of the next end step, return those creatures to their owner's hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("RandomEncounter.RandomEncounterEffect", apply)];

/// Shuffles your library, mills four cards, puts each creature card milled onto the battlefield with haste, and sets a
/// delayed trigger to return those creatures to their owner's hand at the beginning of the next end step.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    if game.player(you).library.is_empty() {
        return Some(());
    }
    let mut library = game.player(you).library.clone();
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;

    let top: Vec<ObjId> = game.player(you).library.iter().take(4).copied().collect();
    note(game, EventKind::Milled, Some(you), None, None, top.len() as i32);
    for c in &top {
        game.move_to(*c, Zone::Graveyard);
    }
    // XMage's `RandomEncounterEffect` filters milled creature cards without checking `Zone.GRAVEYARD`, so cards
    // whose graveyard replacement moved them elsewhere (e.g. Blightsteel Colossus) are still put onto the battlefield.
    let creatures: Vec<ObjId> = top.into_iter().filter(|c| game.obj(*c).def.is(CardType::Creature)).collect();
    if !creatures.is_empty() && !put_cards(game, d, you, &creatures, crate::card::PutCards::Battlefield) {
        return None;
    }
    let entered: Vec<(ObjId, u32)> = creatures
        .into_iter()
        .filter(|c| game.obj(*c).zone == Zone::Battlefield)
        .map(|c| (c, game.obj(c).zcc))
        .collect();
    for (p, zcc) in &entered {
        Arc::make_mut(&mut game.grants).push(crate::state::Grant {
            target: *p,
            zcc: *zcc,
            ability: AbilityDef::HasteAbility,
            until_end_of_turn: false,
            until_turn_of: None,
        });
    }
    // Java unconditionally registers the delayed trigger even if no creature cards were put onto the battlefield.
    let delayed = Delayed {
        rule: "At the beginning of the next end step, return those creatures to their owner's hand.".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![EffectDef::ReturnToHandTargetEffect],
        source_zcc: cx.source.1,
        fixed: entered,
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_next_end_step.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), you) });
    Some(())
}
