//! Nullhide Ferox: "Hexproof. You can't cast noncreature spells. {2}: Nullhide Ferox loses all abilities until end of
//! turn. Any player may activate this ability. If a spell or ability an opponent controls causes you to discard
//! Nullhide Ferox, put it onto the battlefield instead of putting it into your graveyard."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::rule("NullhideFerox.NullhideFeroxCantCastEffect", Rule::CantCast(cant_cast_noncreature)),
    Handler::effect("NullhideFerox.NullhideFeroxLoseAbilitiesEffect", lose_abilities),
];

/// `CAST_SPELL`: the controller can't cast a spell whose face isn't a creature.
fn cant_cast_noncreature(_: &Game, cx: &StaticCx, seat: Seat, _: ObjId, face: &CardDef) -> bool {
    seat == cx.controller && !face.is(CardType::Creature)
}

/// `LoseAllAbilitiesTargetEffect(Duration.EndOfTurn)` pointed at the source permanent while it is on the battlefield.
fn lose_abilities(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let src = cx.source_id();
    cx.run_on(game, d, &[EffectDef::LoseAllAbilitiesTargetEffect], vec![Target::Obj(src)]);
    let ob = game.obj_mut(src);
    ob.lost_all = ob.lost_all.max(1);
    Some(())
}
