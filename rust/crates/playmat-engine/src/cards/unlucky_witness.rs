//! Unlucky Witness: "When Unlucky Witness dies, exile the top two cards of your library. Until your next end step, you
//! may play one of those cards."

use super::*;
use crate::state::ResolvedStatic;

const PLAY_HANDLER: &str = "UnluckyWitness.UnluckyWitnessPlayEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("UnluckyWitness.UnluckyWitnessEffect", exile_top_two),
    Handler::as_though("UnluckyWitness.UnluckyWitnessPlayEffect", AsThough::PlayThen(can_play, cast_one)),
];

/// Exiles the top two cards of the controller's library and registers a lasting as-though permission allowing them to
/// play one of those cards until their next end step.
fn exile_top_two(game: &mut Game, _: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let cards: Vec<ObjId> = game.player(you).library.iter().take(2).copied().collect();
    for c in &cards {
        game.move_to(*c, Zone::Exile);
    }
    let targets: Vec<(Target, u32)> = cards
        .into_iter()
        .filter(|c| game.obj(*c).zone == Zone::Exile)
        .map(|c| (Target::Obj(c), game.obj(c).zcc))
        .collect();
    if targets.is_empty() {
        return Some(());
    }
    let seats = game.seats();
    let active = game.active.unwrap_or(you);
    let until = if active == you && !matches!(game.step, Some(Step::EndTurn | Step::Cleanup)) {
        game.turn
    } else {
        let delta = (you + seats - active) % seats;
        game.turn + (if delta == 0 { seats } else { delta }) as u32
    };
    let handler: StaticHandler = serde_json::from_value(serde_json::json!(PLAY_HANDLER)).ok()?;
    let effect = EffectDef::CardStatic {
        handler,
        args: vec![until.to_string()],
        effects: Vec::new(),
        filters: Vec::new(),
        abilities: Vec::new(),
    };
    let r = ResolvedStatic {
        effect,
        source: cx.source_id(),
        controller: you,
        timestamp: game.timestamp(),
        targets,
        until_turn_of: None,
        lasting: true,
    };
    game.card_statics.push(r);
    Some(())
}

/// Permits playing one card from this trigger's exiled batch until the controller's next end step.
fn can_play(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, _: &CardDef) -> Option<PlayWay> {
    let until = u32::try_from(cx.arg_int(0)?).ok()?;
    if game.turn > until || (game.turn == until && matches!(game.step, Some(Step::EndTurn | Step::Cleanup))) {
        return None;
    }
    let o = game.obj(id);
    if seat != cx.controller || o.zone != Zone::Exile {
        return None;
    }
    if !cx.targets.iter().any(|(t, z)| *t == Target::Obj(id) && *z == o.zcc) {
        return None;
    }
    if !cx.targets.iter().all(|(t, z)| matches!(t, Target::Obj(c) if game.obj(*c).zone == Zone::Exile && game.obj(*c).zcc == *z)) {
        return None;
    }
    Some(PlayWay::default())
}

/// `UnluckyWitnessWatcher`: once one spell from this batch is cast through this effect, none of the remaining cards in
/// that batch can be played with it.
fn cast_one(game: &mut Game, _: &mut dyn Decider, source: ObjId, controller: Seat, spell: ObjId) -> Option<()> {
    let zcc = game.obj(spell).zcc;
    if let Some(r) = game.card_statics.iter_mut().find(|r| {
        r.source == source
            && r.controller == controller
            && matches!(&r.effect, EffectDef::CardStatic { handler, .. } if handler.java() == PLAY_HANDLER)
            && r.targets.iter().any(|(t, z)| *t == Target::Obj(spell) && (*z == zcc || *z + 1 == zcc))
    }) {
        r.targets.clear();
    }
    Some(())
}
