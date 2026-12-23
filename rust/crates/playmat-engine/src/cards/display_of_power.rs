//! Display of Power: "This spell can't be copied. Copy any number of target instant and/or sorcery spells. You may
//! choose new targets for the copies."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DisplayOfPower.DisplayOfPowerEffect", apply)];

/// Copies each targeted instant or sorcery spell currently on the stack under the controller's control, allowing
/// new targets for each copy.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    for target in cx.objs(0) {
        let Some(original) = game.stack.iter().find(|s| s.card == target && s.ability.is_none()).cloned() else {
            continue;
        };
        copy_spell(game, d, &original, you);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
