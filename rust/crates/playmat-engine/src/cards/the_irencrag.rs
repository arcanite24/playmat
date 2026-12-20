//! The Irencrag: "{T}: Add {C}. Whenever a legendary creature you control enters, you may have The Irencrag become a
//! legendary Equipment artifact named Everflame, Heroes' Legacy. If you do, it gains equip {3} and 'Equipped creature
//! gets +3/+3' and loses all other abilities."

use super::*;
use crate::card::{Amount, Filter, Pred};

pub const HANDLERS: &[Handler] = &[Handler::effect("TheIrencrag.TheIrencragBecomesContinuousEffect", apply)];

/// Artifact subtypes retained by Java's `retainAllArtifactSubTypes` (`card.rs` `NON_CREATURE_TYPES` artifact group).
const ARTIFACT_SUBTYPES: &[&str] = &[
    "Attraction",
    "Blood",
    "Bobblehead",
    "Book",
    "Clue",
    "Communicator",
    "Contraption",
    "Equipment",
    "Food",
    "Fortification",
    "Gold",
    "Heartwood",
    "Incubator",
    "Infinity",
    "Junk",
    "Lander",
    "Map",
    "Mutagen",
    "Powerstone",
    "Spacecraft",
    "Stone",
    "Treasure",
    "Vehicle",
    "Vibranium",
];

/// Transforms The Irencrag in place into the legendary Equipment artifact named Everflame, Heroes' Legacy with
/// `equip {3}` and `"Equipped creature gets +3/+3."`, removing all other abilities while it stays on the battlefield.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let (src, zcc) = cx.source;
    let equip = AbilityDef::EquipAbility {
        effects: vec![EffectDef::EquipEffect],
        cost: vec![CostDef::ManaCost { cost: "{3}".into() }],
        targets: vec![TargetDef::TargetPermanent {
            filter: Filter::of(vec![
                Pred::Type { t: CardType::Creature },
                Pred::Controller { who: "you".into() },
            ]),
            min: 1,
            max: 1,
            distribute: None,
            x_count: false,
            count: None,
        }],
        colorless_discount: 0,
        equipment_discount: false,
        limit: 0,
        rule: "Equip {3}".into(),
    };
    let boost = AbilityDef::SimpleStaticAbility {
        effects: vec![EffectDef::BoostEnchantedEffect { power: Amount::Fixed(3), toughness: Amount::Fixed(3) }],
        graveyard: false,
        rule: "Equipped creature gets +3/+3.".into(),
    };
    let old = game.obj(src).def.clone();
    let mut def = (*old).clone();
    def.name = "Everflame, Heroes' Legacy".into();
    def.types = vec![CardType::Artifact];
    if !def.supertypes.iter().any(|s| s == "LEGENDARY") {
        def.supertypes.push("LEGENDARY".into());
    }
    def.subtypes.retain(|s| ARTIFACT_SUBTYPES.contains(&s.as_str()));
    def.all_creature_types = false;
    if !def.subtypes.iter().any(|s| s == "Equipment") {
        def.subtypes.push("Equipment".into());
    }
    def.abilities = vec![equip, boost];
    let o = game.obj_mut(src);
    if o.printed_def.is_none() {
        o.printed_def = Some(old);
    }
    o.def = Arc::new(def);
    Arc::make_mut(&mut game.grants).retain(|g| !(g.target == src && g.zcc == zcc));
    Some(())
}
