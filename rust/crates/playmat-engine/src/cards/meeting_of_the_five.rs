//! Meeting of the Five: "Exile the top ten cards of your library. You may cast spells with exactly three colors from
//! among them this turn. Add {W}{W}{U}{U}{B}{B}{R}{R}{G}{G}. Spend this mana only to cast spells with exactly three
//! colors."

use super::*;
use crate::card::AbilityDef;
use crate::state::ResolvedStatic;

const CAST_HANDLER: &str = "MeetingOfTheFive.MeetingOfTheFiveCastEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("MeetingOfTheFive.MeetingOfTheFiveExileEffect", exile_top_ten),
    Handler::as_though("MeetingOfTheFive.MeetingOfTheFiveCastEffect", AsThough::Play(cast_three_colors)),
    Handler::spend("MeetingOfTheFive.MeetingOfTheFiveManaBuilder", spend_three_colors),
];

/// Exiles the top ten cards of the controller's library and registers a this-turn `AsThough::Play` static allowing
/// spells with exactly three colors to be cast from among them.
fn exile_top_ten(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let cards: Vec<ObjId> = game.player(you).library.iter().take(10).copied().collect();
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
    let effect: EffectDef =
        serde_json::from_value(serde_json::json!({"class": "CardStatic", "handler": CAST_HANDLER})).ok()?;
    let timestamp = game.timestamp();
    game.card_statics.push(ResolvedStatic {
        effect,
        source: cx.source_id(),
        controller: you,
        timestamp,
        targets,
        until_turn_of: None,
        lasting: false,
    });
    Some(())
}

/// Allows casting nonland spells with exactly three colors from among this resolution's still-exiled cards this turn.
fn cast_three_colors(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, face: &CardDef) -> Option<PlayWay> {
    if seat != cx.controller {
        return None;
    }
    let o = game.obj(id);
    if o.zone != Zone::Exile || !cx.targets.iter().any(|(t, z)| *t == Target::Obj(id) && *z == o.zcc) {
        return None;
    }
    if face.types.contains(&CardType::Land) || face.has(&AbilityDef::DevoidAbility) || face.colors.len() != 3 {
        return None;
    }
    Some(PlayWay::default())
}

/// `MeetingOfTheFiveManaCondition`: spend this mana only to cast spells with exactly three colors.
fn spend_three_colors(game: &Game, cx: &SpendCx) -> bool {
    if !cx.spell() || game.obj(cx.on).def.has(&AbilityDef::DevoidAbility) {
        return false;
    }
    game.colors(cx.on).len() == 3
}
