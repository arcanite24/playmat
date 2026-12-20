//! Storm of Memories: "Exile an instant or sorcery card with mana value 3 or less from your graveyard at random.
//! You may cast it without paying its mana cost. If that spell would be put into a graveyard, exile it instead."

use super::*;
use crate::state::ResolvedStatic;

const EXILE_HANDLER: &str = "StormOfMemories.StormOfMemoriesReplacementEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("StormOfMemories.StormOfMemoriesEffect", apply),
    Handler::replacement(
        "StormOfMemories.StormOfMemoriesReplacementEffect",
        &[EventType::ZoneChange],
        exile_applies,
        exile_replace,
    ),
];

/// Exiles a random instant or sorcery card with mana value 3 or less from the controller's graveyard, offers to cast
/// it without paying its mana cost, and if cast replaces putting it into a graveyard with exiling it this turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let candidates: Vec<ObjId> = game
        .player(you)
        .graveyard
        .iter()
        .copied()
        .filter(|&c| {
            let o = game.obj(c);
            (o.is(CardType::Instant) || o.is(CardType::Sorcery)) && o.def.mana_value() < 4
        })
        .collect();
    if candidates.is_empty() {
        return Some(());
    }
    let idx = if candidates.len() > 1 { game.rng.next_int_bound(candidates.len() as i32) as usize } else { 0 };
    let card = candidates[idx];
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone != Zone::Exile {
        return Some(());
    }
    let message = format!("Cast spell without paying its mana cost ({})?", log::object(game, card));
    if !choose_use(game, d, you, &message)? {
        return Some(());
    }
    let cast = cast_free(game, d, you, card);
    if d.stopped() {
        return None;
    }
    if cast {
        let zcc = game.obj(card).zcc;
        let static_eff: EffectDef =
            serde_json::from_value(serde_json::json!({"class": "CardStatic", "handler": EXILE_HANDLER})).ok()?;
        let timestamp = game.timestamp();
        game.card_statics.push(ResolvedStatic {
            effect: static_eff,
            source: cx.source_id(),
            controller: you,
            timestamp,
            targets: vec![(Target::Obj(card), zcc)],
            until_turn_of: None,
            lasting: false,
        });
    }
    Some(())
}

/// Replaces putting the tracked spell object into a graveyard with exiling it for the rest of the turn.
fn exile_applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    let Some(id) = ev.target else { return false };
    ev.to == Some(Zone::Graveyard)
        && cx.targets.iter().any(|(t, zcc)| *t == Target::Obj(id) && game.obj(id).zcc == *zcc)
}

fn exile_replace(_: &mut Game, _: &StaticCx, ev: &mut Event) -> bool {
    ev.to = Some(Zone::Exile);
    false
}
