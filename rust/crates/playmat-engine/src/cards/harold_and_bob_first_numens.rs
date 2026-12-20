//! Harold and Bob, First Numens: "When Harold and Bob, First Numens dies, if it was a creature, return it to the
//! battlefield. It's an Aura enchantment with enchant Forest you control and 'Enchanted Forest has "{T}: Add three
//! mana of any one color. You get two rad counters."' Harold and Bob loses all other abilities."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("HaroldAndBobFirstNumens.HaroldAndBobReturnEffect", return_effect),
    Handler::condition("HaroldAndBobFirstNumens.HaroldAndBobWasCreatureCondition", was_creature),
    Handler::effect("HaroldAndBobFirstNumens.AddRadCountersEffect", add_rad_counters),
];

/// Checks whether the permanent that left the battlefield was a creature.
fn was_creature(game: &Game, _you: Seat, src: ObjId) -> bool {
    let o = game.obj(src);
    o.lki_def.as_ref().unwrap_or(&o.def).types.contains(&CardType::Creature)
}

/// Adds two rad counters to the controller of the enchanted Forest's mana ability.
fn add_rad_counters(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let counters = &mut game.player_mut(cx.controller()).counters;
    match counters.iter_mut().find(|(n, _)| n == "rad") {
        Some(entry) => entry.1 += 2,
        None => counters.push(("rad".to_string(), 2)),
    }
    Some(())
}

/// Returns Harold and Bob from the graveyard as an Aura enchanting a Forest you control, losing all other abilities.
fn return_effect(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    if game.obj(src).zone != Zone::Graveyard || game.obj(src).zcc != zcc {
        return Some(());
    }
    let forests: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| game.obj(id).controller == you && game.has_subtype(id, "Forest") && !game.obj(id).phased_out)
        .collect();
    let chosen_forest = if !forests.is_empty() {
        let chosen = choose_cards(game, d, you, &forests, &forests, 1, 1, "Forest you control")?;
        chosen.first().copied()
    } else {
        None
    };

    let original = game.obj(src).def.clone();
    let mut aura = (*original).clone();
    aura.types = vec![CardType::Enchantment];
    aura.subtypes = vec!["Aura".to_string()];
    aura.abilities.clear();
    aura.spell.targets = vec![serde_json::from_value(serde_json::json!({
        "class": "TargetPermanent",
        "filter": [{"p": "subtype", "s": "Forest"}, {"p": "controller", "who": "you"}],
    }))
    .unwrap()];
    aura.abilities.push(
        serde_json::from_value(serde_json::json!({
            "class": "SimpleStaticAbility",
            "rule": "Enchant Forest you control",
            "effects": [],
        }))
        .unwrap(),
    );
    aura.abilities.push(
        serde_json::from_value(serde_json::json!({
            "class": "SimpleStaticAbility",
            "rule": "Enchanted Forest has \"{T}: Add three mana of any one color. You get two rad counters.\"",
            "effects": [
                {
                    "class": "GainAbilityAttachedEffect",
                    "ability": {
                        "class": "AnyColorManaAbility",
                        "amount": 3,
                        "effects": [
                            {
                                "class": "CardEffect",
                                "handler": "HaroldAndBobFirstNumens.AddRadCountersEffect",
                            }
                        ],
                        "rule": "{T}: Add three mana of any one color. You get two rad counters.",
                    },
                }
            ],
        }))
        .unwrap(),
    );

    if let Some(forest) = chosen_forest {
        let f_zcc = game.obj(forest).zcc;
        game.attach_entering = Some((src, forest, f_zcc));
    }
    game.obj_mut(src).def = Arc::new(aura);
    enter_battlefield(game, d, src, you, false);
    if game.attach_entering.is_some_and(|(a, _, _)| a == src) {
        game.attach_entering = None;
    }
    if game.obj(src).zone == Zone::Battlefield {
        game.obj_mut(src).printed_def = Some(original);
    } else {
        game.obj_mut(src).def = original;
    }
    if d.stopped() {
        return None;
    }
    Some(())
}
