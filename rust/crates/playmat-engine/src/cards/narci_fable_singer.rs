//! Narci, Fable Singer: "Whenever the final chapter ability of a Saga you control resolves, each opponent loses X
//! life and you gain X life, where X is that Saga's mana value."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("NarciFableSinger.NarciFableSingerEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(saga) = cx.obj(0).or_else(|| {
        cx.item.targets.first().and_then(|ts| ts.first()).and_then(|t| match *t {
            Target::Obj(o) => Some(o),
            Target::Player(_) => None,
        })
    }) else {
        return Some(());
    };
    let o = game.obj(saga);
    let def = o.lki_def.as_ref().unwrap_or(&o.def);
    let value = def.mana_value() as i32;
    if value > 0 {
        for opp in game.opponents_of(you) {
            lose_life_by(game, opp, value, Some(cx.source_id()), false);
        }
        gain_life(game, you, value);
    }
    Some(())
}
