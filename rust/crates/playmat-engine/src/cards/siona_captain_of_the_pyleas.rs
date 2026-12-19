//! Siona, Captain of the Pyleas: "When Siona, Captain of the Pyleas enters, look at the top seven cards of your
//! library. You may reveal an Aura card from among them and put it into your hand. Put the rest on the bottom of your
//! library in a random order. Whenever an Aura you control becomes attached to a creature you control, create a 1/1
//! white Human Soldier creature token."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "SionaCaptainOfThePyleas.SionaCaptainOfThePyleasAbility",
    "new AttachedTriggeredAbility(new CreateTokenEffect(new HumanSoldierToken()), TargetController.YOU)",
    aura_attached_to_creature,
)];

/// Matches Java's `SionaCaptainOfThePyleasAbility.checkTrigger`: an Aura you control (on the battlefield) becomes
/// attached to a creature you control (permanent or LKI battlefield). No intervening-if recheck on resolve.
fn aura_attached_to_creature(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let Some(attachment) = item.entering else { return false };
    let Some(Target::Obj(permanent)) = item.targets.first().and_then(|g| g.first()).copied() else {
        return false;
    };
    let att_obj = game.obj(attachment);
    if att_obj.zone != Zone::Battlefield
        || att_obj.controller != item.controller
        || !game.has_subtype(attachment, "Aura")
    {
        return false;
    }
    let perm_obj = game.obj(permanent);
    if perm_obj.controller != item.controller {
        return false;
    }
    if perm_obj.zone == Zone::Battlefield {
        game.has_type(permanent, CardType::Creature)
    } else if let Some(lki) = &perm_obj.lki_def {
        lki.types.contains(&CardType::Creature)
    } else {
        game.has_type(permanent, CardType::Creature)
    }
}
