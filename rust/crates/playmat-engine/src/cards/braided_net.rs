//! Braided Net // Braided Quipu:
//! Front: "Braided Net enters with three net counters on it. {T}, Remove a net counter from Braided Net: Tap another
//! target nonland permanent. Its activated abilities can't be activated for as long as it remains tapped. Craft with
//! artifact {1}{U}."
//! Back: "{3}{U}, {T}: Draw a card for each artifact you control, then put Braided Quipu into its owner's library
//! third from the top."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::rule("BraidedNet.BraidedNetEffect", Rule::CantUseActivatedAbilities(cant_use)).lasting(),
    Handler::effect("BraidedNet.BraidedQuipuEffect", tuck)
        .effects(&["new PutIntoLibraryNFromTopTargetEffect(3)"]),
];

/// Stops the targeted permanent's activated abilities (including mana abilities) for as long as it remains tapped.
fn cant_use(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    cx.target_obj(game, 0) == Some(id) && game.obj(id).zone == Zone::Battlefield && game.obj(id).tapped
}

/// Puts Braided Quipu into its owner's library third from the top if it is still on the battlefield.
fn tuck(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if cx.source_on_battlefield(game) {
        if let Some(eff) = cx.effects.first() {
            cx.run_on(game, d, std::slice::from_ref(eff), vec![Target::Obj(cx.source_id())]);
        }
    }
    Some(())
}
