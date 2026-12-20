//! `DamageTargetAndSelfEffect`: deals simultaneous damage to each target and to the source permanent.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DamageTargetAndSelfEffect", apply).args(&["int", "int"])];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let first = cx.arg_int(0).unwrap_or(0);
    let second = cx.arg_int(1).unwrap_or(first);
    let source = cx.source_id();
    if let Some(group) = cx.legal.first() {
        for t in group {
            match *t {
                Target::Obj(o) if game.obj(o).zone == Zone::Battlefield => {
                    deal_damage(game, source, Target::Obj(o), first, false);
                }
                Target::Player(p) => {
                    deal_damage(game, source, Target::Player(p), first, false);
                }
                _ => {}
            }
        }
    }
    if cx.source_on_battlefield(game) {
        deal_damage(game, source, Target::Obj(source), second, false);
    }
    Some(())
}
