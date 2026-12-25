//! Myr Battlesphere: "When Myr Battlesphere enters the battlefield, create four 1/1 colorless Myr artifact creature
//! tokens. Whenever Myr Battlesphere attacks, you may tap X untapped Myr you control. If you do, Myr Battlesphere
//! gets +X/+0 until end of turn and deals X damage to defending player."

use super::*;
use crate::card::Amount;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "MyrBattlesphere.MyrBattlesphereTriggeredAbility",
        r#"new AttacksTriggeredAbility(new MyrBattlesphereEffect(), true, "", SetTargetPointer.PLAYER)"#,
        any_batch,
    ),
    Handler::effect("MyrBattlesphere.MyrBattlesphereEffect", apply),
];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut tapped = 0i32;
    loop {
        let candidates: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&o| {
                !game.obj(o).phased_out
                    && game.obj(o).controller == you
                    && game.has_subtype(o, "Myr")
                    && !game.obj(o).tapped
            })
            .collect();
        // XMage uses `new TargetPermanent(0, 1, filter, true)` + `controller.choose(...)` in a loop: with min=0,
        // `canChoose` is always true, so Java still prompts once even with 0 untapped Myr until the player picks Done.
        let chosen = choose_cards(game, d, you, &candidates, &candidates, 0, 1, "")?;
        let Some(&myr) = chosen.first() else {
            break;
        };
        if game.obj(myr).zone == Zone::Battlefield && !game.obj(myr).tapped {
            tap(game, myr);
            tapped += 1;
        }
    }
    if tapped > 0 {
        let boost = EffectDef::BoostSourceEffect {
            power: Amount::Fixed(tapped),
            toughness: Amount::Fixed(0),
            duration: Duration::EndOfTurn,
        };
        cx.run(game, d, &[boost]);
        if let Some(player) = cx.player(0) {
            deal_damage(game, cx.source_id(), Target::Player(player), tapped, false);
        }
    }
    Some(())
}
