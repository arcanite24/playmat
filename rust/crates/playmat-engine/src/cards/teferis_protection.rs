//! Teferi's Protection: "Until your next turn, your life total can't change, and you have protection from
//! everything. All permanents you control phase out. Exile Teferi's Protection."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("TeferisProtection.TeferisProtectionEffect", gain_protection)
        .effects(&["new GainAbilityControllerEffect(new ProtectionFromEverythingAbility(), Duration.UntilYourNextTurn)"]),
    Handler::effect("TeferisProtection.TeferisProtectionPhaseOutEffect", phase_out_yours),
];

fn gain_protection(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    cx.run(game, d, cx.effects);
    (!d.stopped()).then_some(())
}

fn phase_out_yours(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let perms: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            !o.phased_out && o.controller == you
        })
        .collect();
    for id in perms {
        game.phase_out(id, false);
    }
    Some(())
}
