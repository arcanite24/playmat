//! Soulfire Grand Master: "Lifelink. Instant and sorcery spells you control have lifelink. {2}{U/R}{U/R}: The next
//! time you cast an instant or sorcery spell from your hand this turn, put that card into your hand instead of your
//! graveyard as it resolves."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "SoulfireGrandMaster.SoulfireGrandMasterCastFromHandReplacementEffect",
    &[EventType::ZoneChange],
    applies,
    replace,
)
.on_start(record_spell_cursor)];

/// Records the index in `game.watch.spells` when the activated ability resolves so we match only the next spell cast.
fn record_spell_cursor(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    cx.set_left(game, game.watch.spells.len() as i32);
    Some(Vec::new())
}

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    let start = cx.left(game, -1);
    if start < 0 || ev.from != Some(Zone::Stack) || ev.to != Some(Zone::Graveyard) {
        return false;
    }
    let Some(target) = ev.target else { return false };
    let next_spell = game.watch.spells.get(start as usize..).and_then(|slice| {
        slice.iter().find(|s| {
            s.caster == cx.controller
                && s.from == Some(Zone::Hand)
                && (game.obj(s.card).is(CardType::Instant) || game.obj(s.card).is(CardType::Sorcery))
        })
    });
    let Some(s) = next_spell else { return false };
    if s.card != target {
        return false;
    }
    let o = game.obj(target);
    o.zone == Zone::Stack
        && !o.token
        && game.resolving_item.as_ref().is_some_and(|r| r.card == target && r.ability.is_none() && r.delayed.is_none())
}

fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    cx.set_left(game, -1);
    ev.to = Some(Zone::Hand);
    false
}
