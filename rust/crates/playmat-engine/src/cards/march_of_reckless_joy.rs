//! March of Reckless Joy: "As an additional cost to cast this spell, you may exile any number of red cards from your
//! hand. This spell costs {2} less to cast for each card exiled this way.
//! Exile the top X cards of your library. You may play up to two of those cards until the end of your next turn."

use super::*;
use crate::state::ResolvedStatic;

const PLAY_HANDLER: &str = "MarchOfRecklessJoy.MarchOfRecklessJoyCondition";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("MarchOfRecklessJoy.MarchOfRecklessJoyEffect", apply),
    Handler::as_though(
        "MarchOfRecklessJoy.MarchOfRecklessJoyCondition",
        AsThough::PlayThen(play, cast),
    ),
];

/// Exiles the top X cards of the controller's library and registers a lasting `AsThough::PlayThen` static
/// permitting up to two spells to be cast from among them until the end of the controller's next turn.
/// Matches XMage's `MarchOfRecklessJoyWatcher`, which counts `SPELL_CAST` events only.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let x = cx.item.x;
    if x < 1 {
        return Some(());
    }
    let cards: Vec<ObjId> = game.player(you).library.iter().take(x as usize).copied().collect();
    if cards.is_empty() {
        return Some(());
    }
    for &c in &cards {
        game.move_to(c, Zone::Exile);
        if game.obj(c).zone == Zone::Exile {
            game.obj_mut(c).exiled_with = Some(cx.source);
        }
    }
    let targets: Vec<(Target, u32)> = cards
        .into_iter()
        .filter(|c| game.obj(*c).zone == Zone::Exile)
        .map(|c| (Target::Obj(c), game.obj(c).zcc))
        .collect();
    if targets.is_empty() {
        return Some(());
    }
    let until = if game.active == Some(you) { game.turn + game.seats() as u32 } else { game.turn + 1 };
    let effect: EffectDef = serde_json::from_value(serde_json::json!({
        "class": "CardStatic",
        "handler": PLAY_HANDLER,
        "args": [until.to_string()],
    }))
    .ok()?;
    let timestamp = game.timestamp();
    game.card_statics.push(ResolvedStatic {
        effect,
        source: cx.source_id(),
        controller: you,
        timestamp,
        targets,
        until_turn_of: None,
        lasting: true,
    });
    Some(())
}

/// Allows playing one of this resolution's still-exiled cards until the end of the controller's next turn,
/// while fewer than two spells have been cast via this permission.
fn play(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, face: &CardDef) -> Option<PlayWay> {
    let until = cx.arg_int(0)?;
    if seat != cx.controller || game.turn > until as u32 || cx.left(game, 2) <= 0 {
        return None;
    }
    let o = game.obj(id);
    if o.zone != Zone::Exile || !cx.targets.iter().any(|(t, z)| *t == Target::Obj(id) && *z == o.zcc) {
        return None;
    }
    if face.types.contains(&CardType::Land) && !can_play_land(game, seat) {
        return None;
    }
    Some(PlayWay::default())
}

/// Decrements the remaining cast count for the resolution whose exiled card was just cast as a spell.
fn cast(game: &mut Game, _d: &mut dyn Decider, source: ObjId, controller: Seat, spell: ObjId) -> Option<()> {
    let spell_zcc = game.obj(spell).zcc;
    let mark = format!("march_reckless_joy_{}_{}", source.0, spell_zcc);
    if game.obj(spell).marks.contains(&mark) {
        return Some(());
    }
    game.obj_mut(spell).marks.push(mark);

    let key = game
        .card_statics
        .iter()
        .find(|r| {
            r.source == source
                && r.controller == controller
                && matches!(
                    &r.effect,
                    EffectDef::CardStatic { handler, .. } if handler.java() == PLAY_HANDLER
                )
                && r.targets.iter().any(|(t, z)| *t == Target::Obj(spell) && *z + 1 == spell_zcc)
        })
        .map(|r| (r.source, r.timestamp));
    if let Some(key) = key {
        match game.static_amounts.iter_mut().find(|(o, t, _)| (*o, *t) == key) {
            Some(e) => e.2 = e.2.saturating_sub(1),
            None => game.static_amounts.push((key.0, key.1, 1)),
        }
    }
    Some(())
}
