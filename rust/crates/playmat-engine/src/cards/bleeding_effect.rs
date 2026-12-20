//! Bleeding Effect: "At the beginning of combat on your turn, creatures you control gain flying until end of turn if
//! a creature card in your graveyard has flying. The same is true for first strike, double strike, deathtouch,
//! hexproof, indestructible, lifelink, menace, reach, trample, and vigilance."

use super::*;
use crate::card::Filter;

pub const HANDLERS: &[Handler] = &[Handler::effect("BleedingEffect.BleedingEffectEffect", apply)];

/// Checks all cards in the controller's graveyard (matching XMage Java's BleedingEffectEffect) for each listed
/// keyword ability and grants each matching keyword to creatures you control until end of turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let gy = game.player(you).graveyard.clone();
    let keywords: [AbilityDef; 11] = [
        AbilityDef::FlyingAbility,
        AbilityDef::FirstStrikeAbility,
        AbilityDef::DoubleStrikeAbility,
        AbilityDef::DeathtouchAbility,
        AbilityDef::HexproofAbility,
        AbilityDef::IndestructibleAbility,
        AbilityDef::LifelinkAbility,
        AbilityDef::MenaceAbility,
        AbilityDef::ReachAbility,
        AbilityDef::TrampleAbility,
        AbilityDef::VigilanceAbility,
    ];
    let mut found: Vec<AbilityDef> = Vec::new();
    for c in gy {
        for a in &game.obj(c).def.abilities {
            let matched = match a {
                AbilityDef::HexproofFromAbility { .. } => Some(AbilityDef::HexproofAbility),
                _ => keywords.iter().find(|k| *k == a).cloned(),
            };
            if let Some(k) = matched {
                if !found.contains(&k) {
                    found.push(k);
                }
            }
        }
    }
    let filter = Filter::of(vec![
        Pred::Type { t: CardType::Creature },
        Pred::Controller { who: "you".into() },
    ]);
    for kw in found {
        let eff = EffectDef::GainAbilityControlledEffect {
            ability: Box::new(kw),
            duration: Duration::EndOfTurn,
            filter: filter.clone(),
            exclude_source: false,
        };
        cx.run(game, d, &[eff]);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
