//! Goblin Tinkerer: "{R}, {T}: Destroy target artifact. That artifact deals damage equal to its mana value to
//! Goblin Tinkerer."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GoblinTinkerer.GoblinTinkererDamageEffect", apply)];

/// The targeted artifact (or its last-known information) deals damage equal to its mana value to Goblin Tinkerer.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let art = cx.obj(0).or_else(|| {
        cx.item.targets.first().and_then(|ts| ts.first()).and_then(|t| {
            if let Target::Obj(o) = t {
                Some(*o)
            } else {
                None
            }
        })
    });
    let Some(art) = art else { return Some(()) };
    let o = game.obj(art);
    let damage = o.lki_def.as_ref().unwrap_or(&o.def).mana_value() as i32;
    let src = cx.source_id();
    if cx.source_on_battlefield(game) && damage > 0 {
        deal_damage(game, art, Target::Obj(src), damage, false);
    }
    Some(())
}
