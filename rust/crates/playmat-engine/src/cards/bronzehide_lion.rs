//! Bronzehide Lion: "When Bronzehide Lion dies, return it to the battlefield. It's an Aura enchantment with enchant
//! creature you control and '{G}{W}: Enchanted creature gains indestructible until end of turn,' and it loses all
//! other abilities."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("BronzehideLion.BronzehideLionReturnEffect", apply),
    Handler::effect("BronzehideLion.BronzehideLionGrantIndestructible", grant_indestructible),
];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let (o, zcc) = cx.source;
    if game.obj(o).zone != Zone::Graveyard || game.obj(o).zcc != zcc {
        return Some(());
    }
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|p| game.obj(*p).controller == controller && game.has_type(*p, CardType::Creature))
        .collect();
    let attach_to = if creatures.is_empty() {
        None
    } else {
        choose_cards(game, d, controller, &creatures, &creatures, 1, 1, "creature you control")?
            .first()
            .copied()
    };
    let original = game.obj(o).def.clone();
    let mut aura = (*original).clone();
    aura.types = vec![CardType::Enchantment];
    aura.subtypes = vec!["Aura".to_string()];
    aura.spell.targets = vec![serde_json::from_value(serde_json::json!({
        "class": "TargetPermanent",
        "filter": [{"p": "type", "t": "CREATURE"}, {"p": "controller", "who": "you"}],
    }))
    .unwrap()];
    aura.abilities = vec![
        serde_json::from_value(serde_json::json!({
            "class": "SimpleStaticAbility",
            "rule": "Enchant creature you control",
            "effects": [],
        }))
        .unwrap(),
        serde_json::from_value(serde_json::json!({
            "class": "SimpleActivatedAbility",
            "cost": [{"class": "ManaCost", "cost": "{G}{W}"}],
            "effects": [{"class": "CardEffect", "handler": "BronzehideLion.BronzehideLionGrantIndestructible"}],
            "rule": "{G}{W}: Enchanted creature gains indestructible until end of turn.",
        }))
        .unwrap(),
    ];
    game.obj_mut(o).def = Arc::new(aura);
    enter_battlefield(game, d, o, controller, false);
    if game.obj(o).zone == Zone::Battlefield {
        game.obj_mut(o).printed_def = Some(original);
        if let Some(target) = attach_to.filter(|t| game.obj(*t).zone == Zone::Battlefield) {
            game.attach_to(o, target, game.obj(target).zcc);
        }
    } else {
        game.obj_mut(o).def = original;
    }
    (!d.stopped()).then_some(())
}

fn grant_indestructible(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(to) = game.attached(cx.source_id()) else {
        return Some(());
    };
    let zcc = game.obj(to).zcc;
    Arc::make_mut(&mut game.grants).push(crate::state::Grant {
        target: to,
        zcc,
        ability: AbilityDef::IndestructibleAbility,
        until_end_of_turn: true,
        until_turn_of: None,
    });
    Some(())
}
