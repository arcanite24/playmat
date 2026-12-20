//! Jetmir's Fixer: "{R}{G}: Jetmir's Fixer gets +1/+1 until end of turn. If mana from a Treasure was spent to activate
//! this ability, put a +1/+1 counter on Jetmir's Fixer instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("JetmirsFixer.JetmirsFixerEffect", apply)];

/// Gives the source +1/+1 until end of turn, or puts a +1/+1 counter on it instead if Treasure mana was spent.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    if game.obj(src).treasure_spent < 1 {
        cx.run(
            game,
            d,
            &[EffectDef::BoostSourceEffect {
                power: Amount::Fixed(1),
                toughness: Amount::Fixed(1),
                duration: Duration::EndOfTurn,
            }],
        );
        return (!d.stopped()).then_some(());
    }
    if cx.source_on_battlefield(game) {
        put_counters(game, src, "+1/+1", 1, cx.controller());
    }
    Some(())
}
