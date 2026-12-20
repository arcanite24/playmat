//! Rootha, Mastering the Moment: "At the beginning of combat on your turn, if you've cast an instant or sorcery spell
//! this turn, create an X/X blue and red Elemental creature token with flying and haste, where X is the greatest mana
//! value among instant and sorcery spells you've cast this turn."

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("RoothaMasteringTheMoment.RoothaMasteringTheMomentEffect", apply),
    Handler::condition("RoothaMasteringTheMoment.RoothaMasteringTheMomentCondition", cast_instant_or_sorcery),
    Handler::value("RoothaMasteringTheMoment.RoothaMasteringTheMomentDynamicValue", greatest_mv),
];

/// True if `you` has cast an instant or sorcery spell this turn.
fn cast_instant_or_sorcery(game: &Game, you: Seat, _source: ObjId) -> bool {
    game.player(you).instants_sorceries_cast >= 1
}

/// Greatest mana value among instant and sorcery spells `you` cast this turn.
fn greatest_mv(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    game.watch
        .spells
        .iter()
        .filter(|s| {
            s.caster == you
                && (game.obj(s.card).def.types.contains(&CardType::Instant)
                    || game.obj(s.card).def.types.contains(&CardType::Sorcery))
        })
        .map(|s| s.mv)
        .max()
        .unwrap_or(0)
}

/// Creates an X/X blue and red Elemental creature token with flying and haste.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let x = greatest_mv(game, cx.controller(), cx.source_id(), cx.item.x);
    let token = TokenDef {
        name: "Elemental Token".into(),
        class: "ElementalXXFlyingHasteToken".into(),
        types: vec![CardType::Creature],
        colors: vec![Color::U, Color::R],
        subtypes: vec!["Elemental".into()],
        power: x,
        toughness: x,
        abilities: vec![AbilityDef::FlyingAbility, AbilityDef::HasteAbility],
        ..TokenDef::default()
    };
    cx.create_tokens(game, d, &token, 1);
    if d.stopped() {
        return None;
    }
    Some(())
}
