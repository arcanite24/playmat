//! Hofri Ghostforge: "Whenever another nontoken creature you control dies, exile it. If you do, create a token
//! that's a copy of that creature, except it's a Spirit in addition to its other types and it has 'When this creature
//! leaves the battlefield, return the exiled card to its owner's graveyard.'"

use super::*;

const RETURN: &str = "HofriGhostforge.HofriGhostforgeReturnEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("HofriGhostforge.HofriGhostforgeEffect", apply),
    Handler::effect("HofriGhostforge.HofriGhostforgeReturnEffect", return_exiled),
];

/// Exiles the dying creature card from the graveyard. If it was exiled, creates a Spirit token copy of it with a
/// leaves-the-battlefield trigger that returns that exiled card to its owner's graveyard.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(dying) = cx.obj(0) else { return Some(()) };
    if game.obj(dying).zone != Zone::Graveyard {
        return Some(());
    }
    game.move_to(dying, Zone::Exile);
    if game.obj(dying).zone != Zone::Exile {
        return Some(());
    }
    let ret_effect: EffectDef =
        serde_json::from_value(serde_json::json!({"class": "CardEffect", "handler": RETURN})).ok()?;
    let leaves_ability = AbilityDef::TriggeredAbility {
        on: Trigger::LeavesBattlefield,
        effects: vec![ret_effect],
        targets: Vec::new(),
        optional: false,
        condition: None,
        trigger_condition: None,
        set_target_pointer: false,
        set_target_pointer_player: false,
        limit_per_turn: None,
        once_each_turn: false,
        modes: Vec::new(),
        mode_count: None,
        that_player_controls: false,
        that_player_name: None,
        that_player_owned: false,
        check: None,
        rule: "When this creature leaves the battlefield, return the exiled card to its owner's graveyard.".into(),
    };
    let mods = |def: &mut CardDef| {
        let can_gain = crate::card::NON_CREATURE_TYPES.contains(&"Spirit")
            || def.types.contains(&CardType::Creature)
            || def.types.contains(&CardType::Kindred);
        if can_gain && !def.subtypes.iter().any(|s| s == "Spirit") {
            def.subtypes.push("Spirit".into());
        }
        def.abilities.push(leaves_ability.clone());
    };
    let made = token_copy_modified(game, d, dying, you, 1, &mods);
    if d.stopped() {
        return None;
    }
    for tok in made {
        let zcc = game.obj(tok).zcc;
        game.exiled_for_source.push((tok, zcc, dying));
    }
    Some(())
}

/// Returns the card exiled for the token that left the battlefield to its owner's graveyard.
fn return_exiled(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let (src, zcc) = cx.source;
    let cards: Vec<ObjId> = game
        .exiled_for_source
        .iter()
        .filter(|(s, z, c)| *s == src && (*z == zcc || *z + 1 == zcc) && game.obj(*c).zone == Zone::Exile)
        .map(|(_, _, c)| *c)
        .collect();
    for c in cards {
        game.move_to(c, Zone::Graveyard);
    }
    Some(())
}
