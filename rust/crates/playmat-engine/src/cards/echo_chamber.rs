//! Echo Chamber: "{4}, {T}: An opponent chooses target creature they control. Create a token that's a copy of that
//! creature. That token gains haste until end of turn. Exile the token at the beginning of the next end step.
//! Activate only as a sorcery."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("EchoChamber.EchoChamberCreateTokenEffect", apply)];

/// Creates a token copy of the targeted creature (also a creature, with haste) and schedules it to be exiled at the
/// beginning of the next end step.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    super::cogwork_assembler::copy_with_haste_exiled(game, d, cx, CardType::Creature)
}
