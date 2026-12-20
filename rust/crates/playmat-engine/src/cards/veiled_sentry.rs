//! Veiled Sentry: "When an opponent casts a spell, if Veiled Sentry is an enchantment, Veiled Sentry becomes an
//! Illusion creature with power and toughness each equal to that spell's mana value."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "VeiledSentry.VeiledSentryEffect",
    is_source,
    Layer::SetCardTypes(creature_only),
)
.on_start(spell_mana_value)
.and_layers(&[Layer::SetSubTypes(illusion_only), Layer::SetPt(spell_mv_pt)])
.lasting()];

/// Captures the mana value of the triggering spell and locks onto this Veiled Sentry permanent.
fn spell_mana_value(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let mv = game
        .resolving_item
        .as_ref()
        .map(|i| {
            i.cast_spell
                .and_then(|s| game.watch.spells.iter().rev().find(|w| w.card == s).map(|w| w.mv))
                .unwrap_or(i.x)
        })
        .unwrap_or(0);
    cx.set_left(game, mv);
    let o = game.obj(cx.source);
    if o.zone == Zone::Battlefield {
        Some(vec![(Target::Obj(cx.source), o.zcc)])
    } else {
        Some(Vec::new())
    }
}

/// Applies only while Veiled Sentry remains the same permanent on the battlefield.
fn is_source(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    cx.target_obj(game, 0) == Some(id) && game.obj(id).zone == Zone::Battlefield
}

/// Replaces all card types with Creature (Layer 4).
fn creature_only(_: &Game, _: &StaticCx, _: ObjId) -> Option<Vec<CardType>> {
    Some(vec![CardType::Creature])
}

/// Replaces all subtypes with Illusion (Layer 4).
fn illusion_only(_: &Game, _: &StaticCx, _: ObjId) -> Option<Vec<String>> {
    Some(vec!["Illusion".into()])
}

/// Sets base power and toughness to the triggering spell's mana value (Layer 7b).
fn spell_mv_pt(game: &Game, cx: &StaticCx, _id: ObjId) -> (i32, i32) {
    let mv = cx.left(game, 0);
    (mv, mv)
}
