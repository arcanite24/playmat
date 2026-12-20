//! Cankerous Thirst: "If {B} was spent to cast this spell, you may have target creature get -3/-3 until end of turn.
//! If {G} was spent to cast this spell, you may have target creature get +3/+3 until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CankerousThirst.CankerousThirstEffect", apply)];

/// Checks whether black and/or green mana was spent to cast the spell and offers each corresponding boost/unboost.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let (src, you) = (cx.source_id(), cx.controller());
    let spent = |g: &Game, c: Color| g.condition_holds(Some(&Condition::ManaColorSpent { color: c, n: 1 }), you, src);
    if spent(game, Color::B) {
        if let Some(t1) = cx.obj(0) {
            if game.obj(t1).zone == Zone::Battlefield {
                let msg = format!("Let {} get -3/-3 until end of turn?", log::object(game, t1));
                if choose_use(game, d, you, &msg)? {
                    let e = EffectDef::BoostTargetEffect {
                        power: crate::card::Amount::Fixed(-3),
                        toughness: crate::card::Amount::Fixed(-3),
                        duration: crate::card::Duration::EndOfTurn,
                    };
                    cx.run_on(game, d, &[e], vec![Target::Obj(t1)]);
                }
            }
        }
    }
    if spent(game, Color::G) {
        if let Some(t2) = cx.obj(1) {
            if game.obj(t2).zone == Zone::Battlefield {
                let msg = format!("Let {} get +3/+3 until end of turn?", log::object(game, t2));
                if choose_use(game, d, you, &msg)? {
                    let e = EffectDef::BoostTargetEffect {
                        power: crate::card::Amount::Fixed(3),
                        toughness: crate::card::Amount::Fixed(3),
                        duration: crate::card::Duration::EndOfTurn,
                    };
                    cx.run_on(game, d, &[e], vec![Target::Obj(t2)]);
                }
            }
        }
    }
    Some(())
}
