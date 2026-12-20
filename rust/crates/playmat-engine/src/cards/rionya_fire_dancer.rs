//! Rionya, Fire Dancer: "At the beginning of combat on your turn, create X tokens that are copies of another target
//! creature you control, where X is one plus the number of instant and sorcery spells you've cast this turn. They gain
//! haste. Exile them at the beginning of the next end step."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("RionyaFireDancer.RionyaFireDancerEffect", apply)];

/// Creates 1 + (instants and sorceries cast by you this turn) token copies of the targeted creature with haste, and
/// schedules them to be exiled at the beginning of the next end step.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let you = cx.controller();
    let count = game
        .watch
        .spells
        .iter()
        .filter(|s| {
            let def = &game.obj(s.card).def;
            s.caster == you && (def.is(CardType::Instant) || def.is(CardType::Sorcery))
        })
        .count() as u32
        + 1;
    let made = token_copy_modified(game, d, target, you, count, &|def| {
        def.abilities.push(AbilityDef::HasteAbility);
    });
    if d.stopped() {
        return None;
    }
    remove_tokens_at_next_end_step(game, &made, cx.source_id(), you, true);
    Some(())
}
