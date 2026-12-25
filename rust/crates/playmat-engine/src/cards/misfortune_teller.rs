//! Misfortune Teller: "Deathtouch. Whenever Misfortune Teller enters the battlefield or deals combat damage to a
//! player, exile target card from a graveyard. If it was a creature card, create a 2/2 black Rogue creature token. If
//! it was a land card, create a Treasure token. Otherwise, you gain 3 life."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "MisfortuneTeller.MisfortuneTellerTriggeredAbility",
        "new OrTriggeredAbility(Zone.BATTLEFIELD, new MisfortuneTellerEffect(), new EntersBattlefieldTriggeredAbility(null), new DealsCombatDamageToAPlayerTriggeredAbility(null, false))",
        any_batch,
    ),
    Handler::effect("MisfortuneTeller.MisfortuneTellerEffect", apply)
        .tokens(&["RogueToken", "TreasureToken"]),
];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(card) = cx.obj(0) else { return Some(()) };
    if !matches!(game.obj(card).zone, Zone::Graveyard) {
        return Some(());
    }
    let creature = game.obj(card).def.types.contains(&CardType::Creature);
    let land = game.obj(card).def.types.contains(&CardType::Land);
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone != Zone::Exile {
        return Some(());
    }
    if creature {
        cx.create_tokens(game, d, &cx.tokens[0], 1);
    }
    if land {
        cx.create_tokens(game, d, &cx.tokens[1], 1);
    }
    if !creature && !land {
        gain_life(game, cx.controller(), 3);
    }
    Some(())
}
