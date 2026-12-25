//! Curse of Shallow Graves: "Enchant player. Whenever a player attacks enchanted player with one or more creatures,
//! that attacking player may create a tapped 2/2 black Zombie creature token."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "CurseOfShallowGraves.CurseOfShallowTriggeredAbility",
        "new EnchantedPlayerAttackedTriggeredAbility(new CurseOfShallowEffect())",
        any_batch,
    ),
    Handler::effect("CurseOfShallowGraves.CurseOfShallowEffect", apply).tokens(&["ZombieToken"]),
];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(attacker) = game.active else {
        return Some(());
    };
    let Some(zombie) = cx.tokens.first() else {
        return Some(());
    };
    if choose_use(game, d, attacker, "Create a tapped 2/2 black Zombie creature token?")? {
        let e = EffectDef::CreateTokenEffect {
            token: zombie.clone(),
            amount: crate::card::Amount::Fixed(1),
            tapped_and_attacking: false,
            tapped: true,
            attacking: false,
            sacrifice_at_end_of_combat: false,
            sacrifice_at_next_end_step: false,
            haste_until_end_of_turn: false,
            also: None,
            additional_tokens: Vec::new(),
            attach_source: None,
        };
        cx.run_as(game, d, &[e], attacker);
    }
    Some(())
}
