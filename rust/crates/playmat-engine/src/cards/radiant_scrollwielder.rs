//! Radiant Scrollwielder: "Instant and sorcery spells you control have lifelink. At the beginning of your upkeep,
//! exile an instant or sorcery card at random from your graveyard. You may cast it this turn. If a spell cast this
//! way would be put into your graveyard, exile it instead."

use super::*;

const REPLACE_HANDLER: &str = "RadiantScrollwielder.RadiantScrollwielderReplacementEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("RadiantScrollwielder.RadiantScrollwielderEffect", apply),
    Handler::replacement(
        "RadiantScrollwielder.RadiantScrollwielderReplacementEffect",
        &[EventType::ZoneChange],
        applies_replace,
        replace_to_exile,
    ),
];

/// Exiles an instant or sorcery card at random from your graveyard, allows you to cast it this turn, and installs a
/// replacement effect so that if that spell cast from exile would go to your graveyard this turn, it is exiled
/// instead.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let candidates: Vec<ObjId> = game
        .player(you)
        .graveyard
        .iter()
        .copied()
        .filter(|c| game.obj(*c).is(CardType::Instant) || game.obj(*c).is(CardType::Sorcery))
        .collect();
    if candidates.is_empty() {
        return Some(());
    }
    let idx = if candidates.len() < 2 { 0 } else { game.rng.next_int_bound(candidates.len() as i32) as usize };
    let card = candidates[idx];
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone != Zone::Exile {
        return Some(());
    }
    game.exiled_for_source.push((cx.source.0, cx.source.1, card));
    let turn = game.turn;
    let o = game.obj_mut(card);
    o.may_play = Some((you, turn));
    o.may_play_end_step = false;
    o.may_play_while = None;
    o.any_mana = false;
    o.cast_only = true;
    let eff: EffectDef =
        serde_json::from_value(serde_json::json!({"class": "CardStatic", "handler": REPLACE_HANDLER})).ok()?;
    cx.run_on(game, d, &[eff], vec![Target::Obj(card)]);
    Some(())
}

/// Applies when the exiled card, having been cast as a spell from exile this turn, would move from the stack to a
/// graveyard. Matching `zcc + 1` and `cast_from == Some(Zone::Exile)` mirrors `RadiantScrollwielderWatcher` and
/// `new MageObjectReference(card, game, 1)` in Java.
fn applies_replace(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    let Some(id) = ev.target else { return false };
    if ev.from != Some(Zone::Stack) || ev.to != Some(Zone::Graveyard) {
        return false;
    }
    let Some((Target::Obj(card), zcc)) = cx.targets.first() else { return false };
    id == *card && game.obj(id).zcc == zcc + 1 && game.obj(id).cast_from == Some(Zone::Exile)
}

/// Exiles the spell instead of putting it into a graveyard.
fn replace_to_exile(_game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    ev.to = Some(Zone::Exile);
    false
}
