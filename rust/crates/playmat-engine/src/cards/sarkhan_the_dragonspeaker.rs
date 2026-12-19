//! Sarkhan, the Dragonspeaker: "+1: Until end of turn, Sarkhan, the Dragonspeaker becomes a legendary 4/4 red Dragon
//! creature with flying, indestructible, and haste."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SarkhanTheDragonspeaker.SarkhanTheDragonspeakerEffect", apply)
    .effects(&[
        "new BecomesCreatureTargetEffect(new CreatureToken(4,4,\"4/4 red Dragon creature\",SubType.DRAGON).withColor(\"R\").withSuperType(SuperType.LEGENDARY).withAbility(FlyingAbility.getInstance()).withAbility(IndestructibleAbility.getInstance()).withAbility(HasteAbility.getInstance()), false, false, Duration.EndOfTurn)",
    ])];

/// Turns Sarkhan, the Dragonspeaker into a legendary 4/4 red Dragon creature with flying, indestructible, and haste
/// until end of turn, replacing its types, subtypes, and color (layers 4, 5, 6, and 7b).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    cx.run_on(game, d, &cx.effects[..1], vec![Target::Obj(cx.source_id())]);
    Some(())
}
