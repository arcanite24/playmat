//! Grandmother Goby: "Whenever you cast a noncreature spell, counter that spell. Create a number of 1/1 blue Merfolk
//! creature tokens equal to the amount of mana spent to cast that spell."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("GrandmotherGoby.GrandmotherGobyEffect", apply).tokens(&["MerfolkToken"])];

/// Creates 1/1 blue Merfolk tokens equal to the total mana spent to cast the triggering spell.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let spell_id = cx.item.cast_spell.or_else(|| {
        cx.item.targets.first()?.first().and_then(|t| if let Target::Obj(o) = t { Some(*o) } else { None })
    });
    let Some(spell_id) = spell_id else { return Some(()) };
    let mana_paid = game.obj(spell_id).mana_spent as i32;
    if mana_paid > 0 {
        cx.create_tokens(game, d, &cx.tokens[0], mana_paid);
    }
    Some(())
}
