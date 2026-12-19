//! Brenard, Ginger Sculptor: "Each creature you control that's a Food or a Golem gets +2/+2 and has trample.
//! Whenever another nontoken creature you control dies, you may exile it. If you do, create a token that's a copy of
//! that creature, except it's a 1/1 Food Golem artifact creature in addition to its other types and it has
//! \"{2}, {T}, Sacrifice this artifact: You gain 3 life.\""

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("BrenardGingerSculptor.BrenardGingerSculptorEffect", apply).tokens(&["FoodToken"]),
];

/// Exiles the died creature card from the graveyard; if exiled, creates a token copy that is a 1/1 Food Golem
/// artifact creature in addition to its other types with the Food ability.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some((died, _)) = cx.item.died else { return Some(()) };
    let cards: Vec<ObjId> = cx.objs(0).into_iter().filter(|&c| game.obj(c).zone == Zone::Graveyard).collect();
    if cards.is_empty() {
        return Some(());
    }
    let mut moved = false;
    for c in cards {
        game.move_to(c, Zone::Exile);
        if game.obj(c).zone == Zone::Exile {
            moved = true;
        }
    }
    if !moved {
        return Some(());
    }
    let food_abilities = cx.tokens.first().map(|t| t.abilities.clone()).unwrap_or_default();
    let mods = |def: &mut CardDef| {
        if !def.types.contains(&CardType::Artifact) {
            def.types.push(CardType::Artifact);
        }
        if !def.types.contains(&CardType::Creature) {
            def.types.push(CardType::Creature);
        }
        if !def.subtypes.iter().any(|s| s == "Food") {
            def.subtypes.push("Food".into());
        }
        if !def.subtypes.iter().any(|s| s == "Golem") {
            def.subtypes.push("Golem".into());
        }
        def.remove_pt_cda();
        def.power = 1;
        def.toughness = 1;
        for ab in &food_abilities {
            if !def.abilities.contains(ab) {
                def.abilities.push(ab.clone());
            }
        }
    };
    token_copy_modified(game, d, died, you, 1, &mods);
    if d.stopped() {
        return None;
    }
    Some(())
}
