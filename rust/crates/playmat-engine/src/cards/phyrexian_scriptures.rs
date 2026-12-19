//! Phyrexian Scriptures: Chapter I's `AddCardTypeTargetEffect(Duration.WhileOnBattlefield, CardType.ARTIFACT)`:
//! "That creature becomes an artifact in addition to its other types."

use super::*;
use crate::card::Duration;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("PhyrexianScriptures.AddCardTypeTargetEffect", apply).args(&["while_on_battlefield", "text"])];

/// Adds the card type from the constructor argument to each legal target permanent while it stays on the battlefield.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let kind = match cx.args.get(1).map(|s| s.trim()) {
        Some("CardType.ARTIFACT") => CardType::Artifact,
        Some("CardType.CREATURE") => CardType::Creature,
        Some("CardType.ENCHANTMENT") => CardType::Enchantment,
        Some("CardType.LAND") => CardType::Land,
        Some("CardType.PLANESWALKER") => CardType::Planeswalker,
        Some("CardType.BATTLE") => CardType::Battle,
        Some("CardType.KINDRED") => CardType::Kindred,
        _ => return Some(()),
    };
    let e = EffectDef::AddCardTypeTargetEffect { types: vec![kind], duration: Duration::WhileOnBattlefield };
    cx.run(game, d, &[e]);
    Some(())
}
