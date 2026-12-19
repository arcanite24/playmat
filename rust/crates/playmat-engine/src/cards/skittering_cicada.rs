//! Skittering Cicada: "Whenever you cast a colorless spell, until end of turn, Skittering Cicada gains trample and gets
//! +X/+X, where X is that spell's mana value."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SkitteringCicada.SkitteringCicadaBoostEffect", apply)];

/// Gives the source +X/+X until end of turn, where X is the triggering spell's mana value (including X if recorded on
/// the stack watch, falling back to LKI/printed mana value).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(Target::Obj(spell_id)) = cx.item.targets.first().and_then(|ts| ts.first()).copied() else {
        return Some(());
    };
    let mv = game
        .watch
        .spells
        .iter()
        .rev()
        .find(|s| s.card == spell_id)
        .map(|s| s.mv)
        .unwrap_or_else(|| {
            let o = game.obj(spell_id);
            o.lki_def.as_ref().unwrap_or(&o.def).mana_value() as i32
        });
    if mv > 0 && cx.source_on_battlefield(game) {
        let src = cx.source_id();
        let zcc = game.obj(src).zcc;
        Arc::make_mut(&mut game.boosts).push(Boost {
            target: src,
            zcc,
            power: mv,
            toughness: mv,
            until_end_of_turn: true,
            until_turn_of: None,
            noncreature_too: false,
            switch: false,
        });
    }
    Some(())
}
