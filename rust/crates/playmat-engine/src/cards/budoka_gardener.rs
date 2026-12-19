//! Budoka Gardener: "{T}: You may put a land card from your hand onto the battlefield. If you control ten or
//! more lands, flip this creature."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("BudokaGardener.BudokaGardenerEffect", apply)
        .effects(&["new CreateTokenEffect(new DokaiWeaverofLifeToken())"]),
];

/// If the controller controls ten or more lands, flips Budoka Gardener into Dokai, Weaver of Life.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let land_count = game
        .battlefield
        .iter()
        .filter(|&&id| game.obj(id).controller == you && !game.obj(id).phased_out && game.has_type(id, CardType::Land))
        .count();
    if land_count < 10 {
        return Some(());
    }
    let ability = AbilityDef::SimpleActivatedAbility {
        effects: cx.effects.to_vec(),
        cost: vec![CostDef::ManaCost { cost: "{4}{G}{G}".into() }, CostDef::TapSourceCost],
        targets: Vec::new(),
        rule: "{4}{G}{G}, {T}: Create an X/X green Elemental creature token, where X is the number of lands you control."
            .into(),
        min_x: 0,
        cant_be_copied: false,
        modes: Vec::new(),
        mode_count: None,
        may_activate: None,
    };
    let flip_token = TokenDef {
        name: "Dokai, Weaver of Life".into(),
        types: vec![CardType::Creature],
        colors: vec![Color::G],
        subtypes: vec!["Human".into(), "Monk".into()],
        supertypes: vec!["LEGENDARY".into()],
        power: 3,
        toughness: 3,
        abilities: vec![ability],
        ..TokenDef::default()
    };
    cx.run(game, d, &[EffectDef::FlipSourceEffect { token: flip_token }]);
    Some(())
}
