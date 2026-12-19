//! Titania's Song: "Each noncreature artifact loses all abilities and becomes an artifact creature with power and
//! toughness each equal to its mana value. If Titania's Song leaves the battlefield, this effect continues until end
//! of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "TitaniasSong.TitaniasSongEffect",
    noncreature_artifact,
    Layer::CardType(add_creature),
)
.args(&["duration"])
.and_layers(&[Layer::LoseAllAbilities, Layer::SetPt(mv_pt)])];

/// Matches noncreature artifacts on the battlefield.
/// Uses `o.is(...)` rather than `game.has_type` so Layer 6 (`LoseAllAbilities`) and Layer 7b (`SetPt`) still affect
/// the same permanents after Layer 4 adds the Creature card type.
/// When created by the leaves-the-battlefield trigger (`Duration.EndOfTurn`), the source no longer needs to be on
/// the battlefield.
fn noncreature_artifact(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let is_eot = cx.args.first().is_some_and(|a| a.trim() == "Duration.EndOfTurn");
    if !is_eot && game.obj(cx.source).zone != Zone::Battlefield {
        return false;
    }
    let o = game.obj(id);
    o.zone == Zone::Battlefield && o.is(CardType::Artifact) && !o.is(CardType::Creature)
}

/// Adds the Creature card type in Layer 4.
fn add_creature(_: &Game, _: &StaticCx, _: ObjId) -> Vec<CardType> {
    vec![CardType::Creature]
}

/// Sets base power and toughness each equal to the artifact's mana value in Layer 7b.
fn mv_pt(game: &Game, _: &StaticCx, id: ObjId) -> (i32, i32) {
    let mv = game.obj(id).def.mana_value() as i32;
    (mv, mv)
}
