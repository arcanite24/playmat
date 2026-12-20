//! `CantBeBlockedByMoreThanOneSourceEffect(1, Duration.EndOfTurn)`:
//! "{this} can't be blocked by more than one creature each combat this turn."
//! (Glorfindel, Dauntless Rescuer; the static form is handled natively in `transpile.py`.)

use super::*;
use crate::card::AbilityDef;
use crate::state::Grant;

pub const HANDLERS: &[Handler] = &[Handler::effect(
    "CantBeBlockedByMoreThanOneSourceEffect",
    apply,
)
.args(&["one_of:1", "one_of:Duration.EndOfTurn"])];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let zcc = game.obj(src).zcc;
    Arc::make_mut(&mut game.grants).push(Grant {
        target: src,
        zcc,
        ability: AbilityDef::SimpleStaticAbility {
            effects: vec![EffectDef::CantBeBlockedByMoreThanOneSourceEffect],
            graveyard: false,
            rule: "{this} can't be blocked by more than one creature.".into(),
        },
        until_end_of_turn: true,
        until_turn_of: None,
    });
    Some(())
}
