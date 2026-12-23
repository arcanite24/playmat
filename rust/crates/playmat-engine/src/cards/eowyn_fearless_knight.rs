//! Eowyn, Fearless Knight: "When Eowyn, Fearless Knight enters, exile target creature an opponent controls with
//! greater power. Legendary creatures you control gain protection from each of that creature's colors until end of
//! turn."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("EowynFearlessKnight.EowynFearlessKnightEffect", apply),
    Handler::predicate("EowynFearlessKnight.EowynFearlessKnightPredicate", greater_power),
];

fn greater_power(game: &Game, _you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
    source.is_some_and(|s| game.power_toughness(s).0 < game.power_toughness(id).0)
}

/// Exiles the target creature, then gives legendary creatures the controller controls protection from each of that
/// creature's colors until end of turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let colors = game.colors(target);
    game.move_to(target, Zone::Exile);
    if colors.is_empty() {
        return Some(());
    }
    let filter = Filter::of(vec![Pred::Type { t: CardType::Creature }, Pred::Supertype { s: "LEGENDARY".into() }]);
    let effects: Vec<EffectDef> = colors
        .into_iter()
        .map(|c| EffectDef::GainAbilityControlledEffect {
            ability: Box::new(AbilityDef::ProtectionFromColorAbility { c }),
            duration: Duration::EndOfTurn,
            filter: filter.clone(),
            exclude_source: false,
        })
        .collect();
    cx.run(game, d, &effects);
    if d.stopped() {
        return None;
    }
    Some(())
}
