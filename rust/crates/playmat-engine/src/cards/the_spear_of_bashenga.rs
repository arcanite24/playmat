//! The Spear of Bashenga: "Whenever equipped creature attacks the monarch, destroy target tapped nonland permanent
//! that player controls." (`TheSpearOfBashengaTriggeredAbility`)

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "TheSpearOfBashenga.TheSpearOfBashengaTriggeredAbility",
    "new AttacksAttachedTriggeredAbility(new DestroyTargetEffect())",
    attacks_monarch,
)];

fn attacks_monarch(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let Some(monarch) = game.monarch else { return false };
    let Some(attached) = game.attached(item.card) else { return false };
    let o = game.obj(attached);
    o.attacking == Some(monarch) && o.attacking_pw.is_none()
}
