//! Flameskull: "Flying. Flameskull can't block. Rejuvenation: When Flameskull dies, exile it. If you do, exile the top
//! card of your library. Until the end of your next turn, you may play one of those cards."

use super::*;

const PLAY_HANDLER: &str = "Flameskull.FlameskullPlayEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("Flameskull.FlameskullEffect", exile_and_allow),
    Handler::as_though("Flameskull.FlameskullPlayEffect", AsThough::PlayThen(play, mark_cast))
        .on_start(point)
        .lasting(),
];

/// Exiles Flameskull from the graveyard (if it is still there and not a token), then exiles the top card of your
/// library and creates an as-though effect letting you play one of those cards until the end of your next turn.
fn exile_and_allow(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let o = game.obj(src);
    if o.token || o.zone != Zone::Graveyard || !(o.zcc == cx.source.1 || o.zcc == cx.source.1 + 1) {
        return Some(());
    }
    let top = game.player(you).library.first().copied();
    game.move_to(src, Zone::Exile);
    if game.obj(src).zone != Zone::Exile {
        return Some(());
    }
    let mut exiled = vec![Target::Obj(src)];
    if let Some(t) = top {
        game.move_to(t, Zone::Exile);
        if game.obj(t).zone == Zone::Exile {
            exiled.push(Target::Obj(t));
        }
    }
    let handler = serde_json::from_value(serde_json::json!(PLAY_HANDLER)).ok()?;
    cx.run_on(
        game,
        d,
        &[EffectDef::CardStatic {
            handler,
            args: Vec::new(),
            effects: Vec::new(),
            filters: Vec::new(),
            abilities: Vec::new(),
        }],
        exiled,
    );
    Some(())
}

/// Records each exiled card with its post-exile zone-change count, followed by `(controller, until_turn)` for
/// `Duration.UntilEndOfYourNextTurn`.
fn point(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let mut out: Vec<(Target, u32)> = cx
        .targets
        .iter()
        .filter_map(|(t, _)| match t {
            Target::Obj(o) => Some((Target::Obj(*o), game.obj(*o).zcc)),
            Target::Player(_) => None,
        })
        .collect();
    let until = if game.active == Some(cx.controller) {
        game.turn + game.seats() as u32
    } else {
        game.turn + 1
    };
    out.push((Target::Player(cx.controller), until));
    Some(out)
}

/// `PLAY_FROM_NOT_OWN_HAND_ZONE`: allows playing either exiled card until the end of your next turn, as long as none
/// of the cards in this effect's group has already been cast via this permission (`FlameskullWatcher`).
fn play(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, _: &CardDef) -> Option<PlayWay> {
    if seat != cx.controller || game.obj(id).zone != Zone::Exile || cx.left(game, 0) != 0 {
        return None;
    }
    let Some((Target::Player(_), until)) = cx.targets.last() else { return None };
    if game.turn > *until {
        return None;
    }
    let zcc = game.obj(id).zcc;
    cx.targets.contains(&(Target::Obj(id), zcc)).then(PlayWay::default)
}

/// Marks the matching `FlameskullPlayEffect` instance as used once a spell is cast through it (`FlameskullWatcher`
/// only watches `SPELL_CAST`).
fn mark_cast(
    game: &mut Game,
    _d: &mut dyn Decider,
    source: ObjId,
    controller: Seat,
    spell: ObjId,
) -> Option<()> {
    let spell_zcc = game.obj(spell).zcc;
    let keys: Vec<(ObjId, u64)> = game
        .card_statics
        .iter()
        .filter(|r| {
            r.source == source
                && r.controller == controller
                && matches!(
                    &r.effect,
                    EffectDef::CardStatic { handler, .. } if handler.java() == PLAY_HANDLER
                )
                && r.targets.iter().any(|(t, z)| *t == Target::Obj(spell) && *z + 1 == spell_zcc)
        })
        .map(|r| (r.source, r.timestamp))
        .collect();
    for key in keys {
        match game.static_amounts.iter_mut().find(|(o, t, _)| (*o, *t) == key) {
            Some(e) => e.2 = 1,
            None => game.static_amounts.push((key.0, key.1, 1)),
        }
    }
    Some(())
}
