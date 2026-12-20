//! Frenzied Fugue: "Enchant permanent. When Frenzied Fugue enters or at the beginning of your upkeep, gain control
//! of enchanted permanent until end of turn. Untap that permanent. It gains haste until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "FrenziedFugue.FrenziedFugueTriggeredAbility",
        "new OrTriggeredAbility(Zone.BATTLEFIELD, new FrenziedFugueEffect(), new EntersBattlefieldTriggeredAbility(null), new BeginningOfUpkeepTriggeredAbility(null))",
        is_attached,
    ),
    Handler::effect("FrenziedFugue.FrenziedFugueEffect", apply).effects(&[
        "new GainControlTargetEffect(Duration.EndOfTurn, true)",
        "new UntapTargetEffect()",
        "new GainAbilityTargetEffect(HasteAbility.getInstance(), Duration.EndOfTurn)",
    ]),
];

/// Matches when the Aura is (or was, as it left the battlefield) attached to a permanent.
fn is_attached(game: &Game, t: &StackItem) -> bool {
    let aura = game.obj(t.card);
    let on = if aura.zone == Zone::Battlefield { aura.attached_to } else { aura.lki_attached_to };
    on.is_some()
}

/// Gains control of the enchanted permanent until end of turn, untaps it, and gives it haste until end of turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let aura = game.obj(cx.source_id());
    let on = if aura.zone == Zone::Battlefield { aura.attached_to } else { aura.lki_attached_to };
    if let Some((attached, zcc)) = on {
        let obj = game.obj(attached);
        if obj.zone == Zone::Battlefield && obj.zcc == zcc {
            cx.run_on(game, d, cx.effects, vec![Target::Obj(attached)]);
        }
    }
    Some(())
}
