//! Kamiz, Obscura Oculus: "Whenever you attack, target attacking creature can't be blocked this turn. It connives.
//! Then choose another attacking creature with lesser power. That creature gains double strike until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("KamizObscuraOculus.KamizDoubleStrikeEffect", apply)
    .effects(&["new GainAbilityTargetEffect(DoubleStrikeAbility.getInstance())"])];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(permanent) = cx.obj(0) else { return Some(()) };
    if game.obj(permanent).zone != Zone::Battlefield {
        return Some(());
    }
    let max_power = game.power_toughness(permanent).0;
    let attackers: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&c| {
            c != permanent
                && game.has_type(c, CardType::Creature)
                && game.obj(c).attacking.is_some()
                && game.power_toughness(c).0 < max_power
        })
        .collect();
    if attackers.is_empty() {
        return Some(());
    }
    let picked = choose_cards(
        game,
        d,
        you,
        &attackers,
        &attackers,
        1,
        1,
        "Choose another attacking creature with lesser power",
    )?;
    if let Some(&chosen) = picked.first() {
        cx.run_on(game, d, &cx.effects[..1], vec![Target::Obj(chosen)]);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
