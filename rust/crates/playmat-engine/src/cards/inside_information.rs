//! Inside Information: "Exile the top X cards of target opponent's library. You may play those cards this turn. If
//! you cast a spell this way, pay life equal to its mana value rather than pay its mana cost."

use super::*;

const CAST: &str = "InsideInformation.InsideInformationCastEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("InsideInformation.InsideInformationExileEffect", apply),
    Handler::as_though("InsideInformation.InsideInformationCastEffect", AsThough::Play(play)),
];

/// Exiles the top X cards of target opponent's library and installs a turn-long as-though static pointing at the
/// exact exiled card objects so they may be played this turn (spells for life equal to their mana value instead of
/// paying their mana cost).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opp) = cx.player(0) else { return Some(()) };
    let x = cx.item.x.max(0) as usize;
    let cards: Vec<ObjId> = game.player(opp).library.iter().take(x).copied().collect();
    if cards.is_empty() {
        return Some(());
    }
    let (src, zcc) = cx.source;
    let mut exiled: Vec<ObjId> = Vec::new();
    for c in cards {
        game.move_to(c, Zone::Exile);
        if game.obj(c).zone == Zone::Exile {
            game.exiled_for_source.push((src, zcc, c));
            exiled.push(c);
        }
    }
    if exiled.is_empty() {
        return Some(());
    }
    let static_eff: EffectDef =
        serde_json::from_value(serde_json::json!({"class": "CardStatic", "handler": CAST})).ok()?;
    let targets: Vec<Target> = exiled.into_iter().map(Target::Obj).collect();
    cx.run_on(game, d, &[static_eff], targets);
    Some(())
}

/// Allows playing lands from the exiled cards and casting nonland spells from them by paying life equal to their mana
/// value instead of paying their mana cost.
fn play(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, face: &CardDef) -> Option<PlayWay> {
    let o = game.obj(id);
    if seat != cx.controller || o.zone != Zone::Exile {
        return None;
    }
    if !cx.targets.iter().any(|(t, zcc)| *t == Target::Obj(id) && *zcc == o.zcc) {
        return None;
    }
    if face.is(CardType::Land) {
        return Some(PlayWay::default());
    }
    let mv = face.mana_value() as i32;
    Some(PlayWay { mana: Some(ManaCost::default()), costs: vec![CostDef::PayLifeCost { amount: mv }] })
}
