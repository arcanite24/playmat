//! Chandra, Hope's Beacon:
//! - "+2: Add two mana in any combination of colors." (`AddManaInAnyCombinationEffect(2)`)
//! - "+1: Exile the top five cards of your library. Until the end of your next turn, you may cast an instant or
//!   sorcery spell from among those exiled cards." (`ChandraHopesBeaconEffect`, `ChandraHopesBeaconPlayEffect`)

use super::*;
use crate::state::ResolvedStatic;

const PLAY_HANDLER: &str = "ChandraHopesBeacon.ChandraHopesBeaconPlayEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("ChandraHopesBeacon.AddManaInAnyCombinationEffect", add_mana).args(&["int"]),
    Handler::effect("ChandraHopesBeacon.ChandraHopesBeaconEffect", exile_top_five),
    Handler::as_though("ChandraHopesBeacon.ChandraHopesBeaconPlayEffect", AsThough::PlayThen(can_cast, cast_one)),
];

/// `AddManaInAnyCombinationEffect(amount)`: `getMultiAmount` over W, U, B, R, G (all on W by default).
fn add_mana(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let n = cx.arg_int(0)?.max(0);
    if n == 0 {
        return Some(());
    }
    let you = cx.controller();
    let mut defaults = vec![0; 5];
    defaults[0] = n;
    let values = multi_amount(game, d, you, defaults, vec![(0, n); 5], (n, n), (None, Vec::new()))?;
    let mut colored = [0u32; 5];
    for (k, v) in values.into_iter().enumerate().take(5) {
        colored[k] = v.max(0) as u32;
    }
    let e = EffectDef::BasicManaEffect { colored, colorless: 0, until_end_of_turn: false };
    cx.run_on(game, d, &[e], Vec::new());
    Some(())
}

fn is_instant_or_sorcery(def: &CardDef) -> bool {
    def.types.contains(&CardType::Instant) || def.types.contains(&CardType::Sorcery)
}

/// Exiles the top five cards of your library and lets you cast one instant or sorcery spell from among them until
/// the end of your next turn (`Duration.UntilEndOfYourNextTurn`).
fn exile_top_five(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let cards: Vec<ObjId> = game.player(you).library.iter().take(5).copied().collect();
    for c in &cards {
        game.move_to(*c, Zone::Exile);
    }
    let targets: Vec<(Target, u32)> = cards
        .into_iter()
        .filter(|c| {
            let o = game.obj(*c);
            o.zone == Zone::Exile
                && (is_instant_or_sorcery(&o.def)
                    || o.def.adventure.as_ref().is_some_and(|a| is_instant_or_sorcery(a)))
        })
        .map(|c| (Target::Obj(c), game.obj(c).zcc))
        .collect();
    if targets.is_empty() {
        return Some(());
    }
    let handler: StaticHandler = serde_json::from_value(serde_json::json!(PLAY_HANDLER)).ok()?;
    let until = game.turn + game.seats() as u32;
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

/// Permits casting an instant or sorcery spell from this activation's exiled batch until the end of your next turn.
fn can_cast(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, face: &CardDef) -> Option<PlayWay> {
    let until = u32::try_from(cx.arg_int(0)?).ok()?;
    if game.turn > until {
        return None;
    }
    let o = game.obj(id);
    (seat == cx.controller
        && o.zone == Zone::Exile
        && is_instant_or_sorcery(face)
        && cx.targets.iter().any(|(t, z)| *t == Target::Obj(id) && *z == o.zcc))
    .then(PlayWay::default)
}

/// `ChandraHopesBeaconWatcher`: once one spell from this batch is cast through this effect, none of the remaining
/// cards in that batch can be cast with it.
fn cast_one(game: &mut Game, _d: &mut dyn Decider, source: ObjId, controller: Seat, spell: ObjId) -> Option<()> {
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
