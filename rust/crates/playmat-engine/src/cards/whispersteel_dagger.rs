//! Whispersteel Dagger: "Equipped creature gets +2/+0. Whenever equipped creature deals combat damage to a player,
//! you may cast a creature spell from that player's graveyard this turn, and you may spend mana as though it were
//! mana of any color to cast that spell. Equip {3}"

use super::*;

const PLAY_HANDLER: &str = "WhispersteelDagger.WhispersteelDaggerCastFromExileEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::as_though("WhispersteelDagger.WhispersteelDaggerCastFromExileEffect", AsThough::PlayThen(can_cast, cast_one)),
    Handler::as_though(
        "WhispersteelDagger.WhispersteelDaggerSpendAnyManaEffect",
        AsThough::SpendManaAsAnyColor(spend_any),
    ),
];

fn matches_target(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, face: &CardDef) -> bool {
    if seat != cx.controller {
        return false;
    }
    let Some(owner) = cx.target_player(0) else {
        return false;
    };
    let o = game.obj(id);
    (o.zone == Zone::Graveyard || o.zone == Zone::Stack)
        && o.owner == owner
        && face.is(CardType::Creature)
        && !face.is(CardType::Land)
}

fn can_cast(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, face: &CardDef) -> Option<PlayWay> {
    (game.obj(id).zone == Zone::Graveyard && matches_target(game, cx, seat, id, face)).then(PlayWay::default)
}

fn cast_one(game: &mut Game, _d: &mut dyn Decider, source: ObjId, controller: Seat, spell: ObjId) -> Option<()> {
    let owner = game.obj(spell).owner;
    if let Some(r) = game.card_statics.iter_mut().find(|r| {
        r.source == source
            && r.controller == controller
            && matches!(&r.effect, EffectDef::CardStatic { handler, .. } if handler.java() == PLAY_HANDLER)
            && r.targets.iter().any(|(t, _)| *t == Target::Player(owner))
    }) {
        r.targets.clear();
    }
    Some(())
}

fn spend_any(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId) -> bool {
    let face = game.obj(id).def.clone();
    matches_target(game, cx, seat, id, &face)
}
