//! Push the Limit: "Return all Mount and Vehicle cards from your graveyard to the battlefield. Sacrifice them at the
//! beginning of the next end step. Vehicles you control become artifact creatures until end of turn. Creatures you
//! control gain haste until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PushTheLimit.PushTheLimitEffect", apply)];

/// Returns all Mount and Vehicle cards from your graveyard to the battlefield and creates a delayed trigger to
/// sacrifice them at the beginning of the next end step.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let cards: Vec<ObjId> = game
        .player(you)
        .graveyard
        .iter()
        .copied()
        .filter(|c| game.has_subtype(*c, "Mount") || game.has_subtype(*c, "Vehicle"))
        .collect();
    if !cards.is_empty() && !put_cards(game, d, you, &cards, crate::card::PutCards::Battlefield) {
        return None;
    }
    let entered: Vec<(ObjId, u32)> = cards
        .into_iter()
        .filter(|c| game.obj(*c).zone == Zone::Battlefield)
        .map(|c| (c, game.obj(c).zcc))
        .collect();
    let delayed = Delayed {
        rule: "At the beginning of the next end step, sacrifice them.".into(),
        sacrifice: entered,
        warp_exile: Vec::new(),
        effects: Vec::new(),
        source_zcc: cx.source.1,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_next_end_step.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), you) });
    Some(())
}
