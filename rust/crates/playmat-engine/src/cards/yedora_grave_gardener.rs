//! Yedora, Grave Gardener: "Whenever another nontoken creature you control dies, you may return it to the
//! battlefield face down under its owner's control. It's a Forest land."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("YedoraGraveGardener.YedoraGraveGardenerEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let cards: Vec<ObjId> = cx
        .objs(0)
        .into_iter()
        .filter(|&c| !game.obj(c).token && game.obj(c).zone == Zone::Graveyard)
        .collect();
    if cards.is_empty() {
        return Some(());
    }
    for c in cards {
        if game.obj(c).zone != Zone::Graveyard {
            continue;
        }
        let owner = game.obj(c).owner;
        let full = game.obj(c).def.clone();
        {
            let o = game.obj_mut(c);
            o.face_up = Some(full);
            o.face_down = true;
            o.face_down_as = None;
            o.def = Arc::new(forest_def());
        }
        enter_battlefield(game, d, c, owner, false);
        if game.obj(c).zone != Zone::Battlefield {
            if let Some(full) = game.obj_mut(c).face_up.take() {
                let o = game.obj_mut(c);
                o.def = full;
                o.face_down = false;
            }
        }
    }
    Some(())
}

fn forest_def() -> CardDef {
    CardDef {
        name: String::new(),
        set: String::new(),
        cost: ManaCost::default(),
        types: vec![CardType::Land],
        subtypes: vec!["Forest".into()],
        supertypes: Vec::new(),
        colors: Vec::new(),
        power: 0,
        toughness: 0,
        abilities: vec![AbilityDef::GreenManaAbility { effects: Vec::new(), cost: Vec::new() }],
        spell: Default::default(),
        loyalty: None,
        defense: None,
        all_creature_types: false,
        adventure: None,
        back: None,
        transform_back: None,
        omen: false,
        aftermath: false,
        fused: false,
        prepare: None,
        room: Vec::new(),
        printed_cost: None,
        hints: Vec::new(),
        hint_abilities: Vec::new(),
    }
}
