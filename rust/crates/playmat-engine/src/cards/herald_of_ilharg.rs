//! Herald of Ilharg: "Whenever you cast a creature spell, put two +1/+1 counters on Herald of Ilharg. If that spell
//! has mana value 5 or greater, Herald of Ilharg deals damage equal to the number of counters on it to each
//! opponent."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HeraldOfIlharg.HeraldOfIlhargEffect", apply)];

/// If the cast creature spell has mana value 5 or greater, deals damage equal to the total number of counters on
/// this permanent to each opponent.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let o = game.obj(src);
    let count: i32 = if o.zone == Zone::Battlefield && o.zcc == cx.source.1 {
        o.counters.iter().map(|(_, n)| *n).sum()
    } else {
        o.lki_counters.iter().map(|(_, n)| *n).sum()
    };
    let Some(spell) = cx.item.cast_spell else {
        return Some(());
    };
    let mv = game
        .watch
        .spells
        .iter()
        .rev()
        .find(|s| s.card == spell)
        .map(|s| s.mv)
        .unwrap_or_else(|| game.obj(spell).def.mana_value() as i32);
    if count < 1 || mv < 5 {
        return Some(());
    }
    for opp in game.opponents_of(you) {
        deal_damage(game, src, Target::Player(opp), count, false);
    }
    Some(())
}
