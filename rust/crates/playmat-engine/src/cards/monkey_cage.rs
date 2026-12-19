//! Monkey Cage: "When a creature enters, sacrifice Monkey Cage and create X 2/2 green Monkey creature tokens, where X
//! is that creature's mana value."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("MonkeyCage.MonkeyCageEffect", apply).tokens(&["MonkeyToken"])];

/// Creates Monkey tokens equal to the mana value of the creature that entered (or its last known information).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let creature = cx.item.entering.or_else(|| cx.obj(0)).or_else(|| {
        cx.item.targets.first().and_then(|ts| ts.first()).and_then(|t| {
            if let Target::Obj(o) = t {
                Some(*o)
            } else {
                None
            }
        })
    });
    let Some(c) = creature else { return Some(()) };
    let o = game.obj(c);
    let mv = o.lki_def.as_ref().unwrap_or(&o.def).mana_value() as i32;
    if mv > 0 {
        cx.create_tokens(game, d, &cx.tokens[0], mv);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
