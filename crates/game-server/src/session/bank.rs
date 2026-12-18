//! The bank of the account (spec 21, section 4): opened by the answer of a banker, it holds kamas and items that stay
//! with the account. Its items are objects of the inventory file in the name of `@<account>`.

use super::*;

use super::dialog::im_message;
use crate::bank::{open_cost, owner as bank_owner, Opening};

/// The dishonor from which the game turns a character away from the bank.
const BANK_DISHONOR_LIMIT: u32 = 1;

/// What the account of the selected character needs: its bag owner, its bank owner and its account name.
struct Who {
    id: CharacterId,
    bag: String,
    account: String,
    vault: String,
}

impl Session {
    fn who(&self, world: &World) -> Option<Who> {
        let id = self.selected?;
        let c = world.characters.get(id)?;
        Some(Who { id, bag: c.name.clone(), account: c.account.clone(), vault: bank_owner(&c.account) })
    }

    /// Writes the objects, the characters and the kamas of the banks in one transaction; a write that fails is printed, the answer stays.
    fn bank_save(&self, world: &World) {
        crate::persist::save(world);
    }

    /// The sheet of the character (`As`) after its kamas changed.
    fn bank_sheet(&self, id: CharacterId, world: &World) -> Option<ServerMessage> {
        let c = world.characters.get(id)?;
        Some(ServerMessage::Stats(sheet(c, &worn_bonus(c, world.inventories, world.items))))
    }

    /// The first question of a banker carries the price of the bank (one kama for each line of the bank) as its only
    /// parameter, when the table gives none.
    pub(super) fn bank_price_param(&self, shown: &mut ServerMessage, world: &World) {
        let (Some(who), ServerMessage::DialogQuestion { params, .. }) = (self.who(world), shown) else {
            return;
        };
        if params.is_empty() {
            params.push(world.inventories.of(&who.vault).len().to_string());
        }
    }

    /// The answer of the banker that opens the bank: the dialog ends (`DV`), the price is paid, then `ECK5` and `EL`.
    pub(super) fn bank_open(&mut self, world: &mut World) -> Reply {
        let mut reply = self.dialog_next(None, vec![], world);
        let Some(who) = self.who(world) else {
            return reply;
        };
        // the game turns a dishonored character away from the bank (`Im183`)
        if world.characters.get(who.id).is_some_and(|c| c.standing.dishonor >= BANK_DISHONOR_LIMIT) {
            reply.messages.push(im_message("183", None));
            return reply;
        }
        let busy = self.bank
            || self.fight.is_some()
            || self.shop.is_some()
            || self.craft.is_some()
            || self.link.is_some_and(|conn| world.presence.trades.busy(conn));
        if busy {
            return reply;
        }
        let cost = i64::try_from(world.inventories.of(&who.vault).len()).unwrap_or(i64::MAX);
        let kamas = world.characters.get(who.id).map_or(0, |c| i64::try_from(c.kamas).unwrap_or(i64::MAX));
        let held = world.banks.lock().unwrap_or_else(|p| p.into_inner()).get(&who.account);
        let Opening::Open { kamas: left, bank, paid } = open_cost(cost, kamas, held) else {
            reply.messages.push(ServerMessage::BankCostRefused(cost.unsigned_abs()));
            return reply;
        };
        if let Some(c) = world.characters.get_mut(who.id) {
            c.kamas = u64::try_from(left).unwrap_or(0);
        }
        world.banks.lock().unwrap_or_else(|p| p.into_inner()).set(&who.account, bank);
        if left != kamas || bank != held {
            self.bank_save(world);
        }
        if let Some(paid) = paid {
            reply.messages.extend(self.bank_sheet(who.id, world));
            reply.messages.push(im_message("020", Some(paid.to_string())));
        }
        reply
            .messages
            .push(ServerMessage::ExchangeStarted { kind: retro_protocol::inventory::EXCHANGE_BANK, target: None });
        reply.messages.push(ServerMessage::BankContents { items: world.inventories.of(&who.vault), kamas: bank });
        self.bank = true;
        reply
    }

    /// `EV`: leaves the bank.
    pub(super) fn bank_leave(&mut self) -> Reply {
        self.bank = false;
        Reply { messages: vec![ServerMessage::ExchangeEnded(String::new())], close: false }
    }

    /// `EMG<kamas>`: a positive amount goes from the character to the bank, a negative one the other way; the amount is
    /// cut at what the giving side has. Answered with the sheet (`As`) and `EsKG`.
    pub(super) fn bank_kamas(&mut self, kamas: i64, world: &mut World) -> Reply {
        if world.presence.moderation.blocked(Block::Trades) {
            return Reply::default(); // `BLOCKTRADE`
        }
        let Some(who) = self.who(world) else {
            return Reply::default();
        };
        if kamas == 0 {
            return Reply::default();
        }
        let mine = world.characters.get(who.id).map_or(0, |c| i64::try_from(c.kamas).unwrap_or(i64::MAX));
        let held = world.banks.lock().unwrap_or_else(|p| p.into_inner()).get(&who.account);
        let moved = if kamas > 0 { kamas.min(mine) } else { kamas.saturating_abs().min(held) };
        let (mine, held) = if kamas > 0 { (mine - moved, held + moved) } else { (mine + moved, held - moved) };
        if let Some(c) = world.characters.get_mut(who.id) {
            c.kamas = u64::try_from(mine).unwrap_or(0);
        }
        world.banks.lock().unwrap_or_else(|p| p.into_inner()).set(&who.account, held);
        self.bank_save(world);
        let mut messages: Vec<ServerMessage> = self.bank_sheet(who.id, world).into_iter().collect();
        messages.push(ServerMessage::BankKamas(held));
        Reply { messages, close: false }
    }

    /// `EMO+<item>|<quantity>` puts an object of the bag in the bank, `EMO-` takes one out. See spec 21, section 4.2.
    pub(super) fn bank_item(&mut self, add: bool, item: u32, quantity: u32, world: &mut World) -> Reply {
        if world.presence.moderation.blocked(Block::Trades) {
            return Reply::default(); // `BLOCKTRADE`
        }
        let Some(who) = self.who(world) else {
            return Reply::default();
        };
        if quantity == 0 {
            return Reply::default();
        }
        let (from, to) = if add { (&who.bag, &who.vault) } else { (&who.vault, &who.bag) };
        let Some(source) = world.inventories.of(from).into_iter().find(|o| o.id == item && o.position.is_none()) else {
            return Reply::default();
        };
        let moved = quantity.min(source.quantity);
        let whole = moved == source.quantity;
        let same = world.inventories.similar(to, source.model, &source.effects);
        // the object arrives in `to`: the one that was there, the same object, or a new one
        let arrived = match (&same, whole) {
            (Some(s), _) => {
                world.inventories.grow(to, s.id, moved);
                s.id
            }
            (None, true) => {
                world.inventories.insert(to, source.clone());
                source.id
            }
            (None, false) => world.inventories.give(to, source.model, moved, &source.effects),
        };
        let left = world.inventories.take(from, source.id, moved).unwrap_or(0);
        let Some(now) = world.inventories.of(to).into_iter().find(|o| o.id == arrived) else {
            return Reply::default();
        };
        let mut messages = Vec::new();
        if add {
            messages.push(bank_entry(&now));
            messages.push(if left == 0 {
                ServerMessage::ItemRemoved(source.id)
            } else {
                ServerMessage::ItemQuantity { id: source.id, quantity: left }
            });
        } else {
            messages.push(if same.is_some() {
                ServerMessage::ItemQuantity { id: now.id, quantity: now.quantity }
            } else {
                ServerMessage::ItemsAdded(vec![now.clone()])
            });
            messages.push(if left == 0 {
                ServerMessage::BankItem(TradeItem {
                    add: false,
                    item: source.id,
                    quantity: 0,
                    model: None,
                    effects: String::new(),
                })
            } else {
                bank_entry(&CarriedItem { quantity: left, ..source.clone() })
            });
        }
        if let Some(c) = world.characters.get(who.id) {
            messages.push(pods_of(c, world.items, world.inventories));
        }
        self.bank_save(world);
        Reply { messages, close: false }
    }
}

/// `EsKO+`: the item of the bank with its total.
fn bank_entry(item: &CarriedItem) -> ServerMessage {
    ServerMessage::BankItem(TradeItem {
        add: true,
        item: item.id,
        quantity: item.quantity,
        model: Some(item.model),
        effects: item.effects.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::session::test_support::*;

    /// Bow in front of a banker (model 100, actor -1) whose first question 318 offers 259 (open the bank) and 329.
    fn banker(kamas: u64) -> (Realm, Session) {
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\n");
        realm.npcs = Npcs::parse("1001:250:2:100:7104:100:0:-1:-1:-1:,,,,:-1\n").unwrap();
        realm.dialogs = Dialogs::parse("N100:318\nQ318::259;329\nQ410::\n").unwrap();
        realm.items = ItemTable::parse("9101:10:1:1:40::\n9102:10:1:1:100::\n").unwrap();
        let id = realm.characters.named("Bow").unwrap().id;
        realm.characters.get_mut(id).unwrap().kamas = kamas;
        let s = enter(&mut realm);
        (realm, s)
    }

    fn open(realm: &mut Realm, s: &mut Session) -> Vec<ServerMessage> {
        realm.handle(s, "DC-1");
        realm.handle(s, "DR318|259").messages
    }

    fn kamas_of(realm: &Realm) -> u64 {
        realm.characters.named("Bow").unwrap().kamas
    }

    fn vault(realm: &Realm) -> Vec<(u32, u32)> {
        realm.inventories.of("@conta").iter().map(|i| (i.model, i.quantity)).collect()
    }

    #[test]
    fn the_banker_question_carries_the_price_and_an_empty_bank_opens_free() {
        let (mut realm, mut s) = banker(5);
        let started = realm.handle(&mut s, "DC-1").messages;
        assert_eq!(
            started[1],
            ServerMessage::DialogQuestion { question: 318, params: vec!["0".into()], answers: vec![259, 329] }
        );
        let opened = realm.handle(&mut s, "DR318|259").messages;
        assert_eq!(
            opened,
            vec![
                ServerMessage::DialogEnded,
                ServerMessage::ExchangeStarted { kind: 5, target: None },
                ServerMessage::BankContents { items: vec![], kamas: 0 },
            ]
        );
        assert_eq!(kamas_of(&realm), 5);
        assert_eq!(realm.handle(&mut s, "EV").messages, vec![ServerMessage::ExchangeEnded(String::new())]);
    }

    #[test]
    fn a_dishonored_character_is_turned_away_from_the_bank() {
        let (mut realm, mut s) = banker(5);
        let id = realm.characters.named("Bow").unwrap().id;
        realm.characters.get_mut(id).unwrap().standing.dishonor = 1;
        let opened = open(&mut realm, &mut s);
        assert_eq!(opened, vec![ServerMessage::DialogEnded, im_message("183", None)]);
    }

    #[test]
    fn the_other_answer_and_other_npcs_do_not_open_it() {
        let (mut realm, mut s) = banker(5);
        realm.handle(&mut s, "DC-1");
        let other = realm.handle(&mut s, "DR318|329").messages;
        assert!(!other.iter().any(|m| matches!(m, ServerMessage::ExchangeStarted { .. })), "{other:?}");
        let (mut realm, mut s) = talking();
        realm.dialogs = Dialogs::parse("N7001:318\nQ318::259\n").unwrap();
        realm.handle(&mut s, "DC-1");
        let none = realm.handle(&mut s, "DR318|259").messages;
        assert!(!none.iter().any(|m| matches!(m, ServerMessage::ExchangeStarted { .. })), "{none:?}");
    }

    #[test]
    fn items_go_in_and_out_stack_and_keep_their_numbers() {
        let (mut realm, mut s) = banker(0);
        let a = realm.inventories.give("Bow", 9101, 5, "");
        realm.handle(&mut s, "DC-1");
        realm.handle(&mut s, "DR318|259");
        // part of the stack: a new object in the bank
        let put = realm.handle(&mut s, &format!("EMO+{a}|2")).messages;
        let vault_id = realm.inventories.of("@conta")[0].id;
        assert_eq!(
            put[0],
            bank_entry(&CarriedItem { id: vault_id, model: 9101, quantity: 2, position: None, effects: "".into() })
        );
        assert_eq!(put[1], ServerMessage::ItemQuantity { id: a, quantity: 3 });
        assert_eq!(put.len(), 3, "the weight follows: {put:?}");
        // more than there is: the whole rest, which joins the bank object
        let rest = realm.handle(&mut s, &format!("EMO+{a}|99")).messages;
        assert_eq!(
            rest[0],
            bank_entry(&CarriedItem { id: vault_id, model: 9101, quantity: 5, position: None, effects: "".into() })
        );
        assert_eq!(rest[1], ServerMessage::ItemRemoved(a));
        assert_eq!(vault(&realm), vec![(9101, 5)]);
        assert!(realm.inventories.of("Bow").is_empty());
        // take two out: a new bag object (OAKO), the bank keeps three
        let out = realm.handle(&mut s, &format!("EMO-{vault_id}|2")).messages;
        let bag = realm.inventories.of("Bow");
        assert_eq!(out[0], ServerMessage::ItemsAdded(bag.clone()));
        assert_eq!(
            out[1],
            bank_entry(&CarriedItem { id: vault_id, model: 9101, quantity: 3, position: None, effects: "".into() })
        );
        // take one more: it joins the bag object
        let more = realm.handle(&mut s, &format!("EMO-{vault_id}|1")).messages;
        assert_eq!(more[0], ServerMessage::ItemQuantity { id: bag[0].id, quantity: 3 });
        // all that is left: the bank object leaves
        let last = realm.handle(&mut s, &format!("EMO-{vault_id}|50")).messages;
        assert_eq!(last[0], ServerMessage::ItemQuantity { id: bag[0].id, quantity: 5 });
        assert_eq!(
            last[1],
            ServerMessage::BankItem(TradeItem {
                add: false,
                item: vault_id,
                quantity: 0,
                model: None,
                effects: String::new()
            })
        );
        assert!(vault(&realm).is_empty());
        assert_eq!(realm.inventories.of("Bow")[0].quantity, 5);
    }

    #[test]
    fn a_worn_item_an_alien_item_and_a_zero_quantity_move_nothing() {
        let (mut realm, mut s) = banker(0);
        let worn = realm.inventories.give("Bow", 9101, 1, "");
        realm.inventories.set_position("Bow", worn, Some(1));
        let plain = realm.inventories.give("Bow", 9102, 1, "");
        realm.handle(&mut s, "DC-1");
        realm.handle(&mut s, "DR318|259");
        assert_eq!(realm.handle(&mut s, &format!("EMO+{worn}|1")), Reply::default());
        assert_eq!(realm.handle(&mut s, &format!("EMO+{plain}|0")), Reply::default());
        assert_eq!(realm.handle(&mut s, "EMO+999|1"), Reply::default());
        assert_eq!(realm.handle(&mut s, &format!("EMO-{plain}|1")), Reply::default(), "not in the bank");
        assert!(vault(&realm).is_empty());
    }

    #[test]
    fn kamas_move_cut_at_what_there_is_and_the_price_counts_the_lines() {
        let (mut realm, mut s) = banker(100);
        let a = realm.inventories.give("Bow", 9101, 1, "");
        let b = realm.inventories.give("Bow", 9102, 1, "");
        open(&mut realm, &mut s);
        let put = realm.handle(&mut s, "EMG250").messages;
        assert_eq!(put.last(), Some(&ServerMessage::BankKamas(100)));
        assert_eq!(kamas_of(&realm), 0);
        let back = realm.handle(&mut s, "EMG-30").messages;
        assert_eq!(back.last(), Some(&ServerMessage::BankKamas(70)));
        assert_eq!(kamas_of(&realm), 30);
        assert_eq!(realm.handle(&mut s, "EMG0"), Reply::default());
        realm.handle(&mut s, &format!("EMO+{a}|1"));
        realm.handle(&mut s, &format!("EMO+{b}|1"));
        realm.handle(&mut s, "EV");
        // two lines: the price is two kamas, taken from the character (it has 30)
        let mut s2 = s;
        realm.handle(&mut s2, "DC-1");
        let opened = realm.handle(&mut s2, "DR318|259").messages;
        assert_eq!(opened[2], info("020", "2"), "{opened:?}");
        assert_eq!(kamas_of(&realm), 28);
        match opened.last() {
            Some(ServerMessage::BankContents { items, kamas }) => assert_eq!((items.len(), *kamas), (2, 70)),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_character_without_kamas_pays_from_the_bank_or_the_bank_stays_closed() {
        let (mut realm, mut s) = banker(0);
        for model in [9101, 9102, 9101 + 3] {
            realm.inventories.give("@conta", model, 1, "");
        }
        realm.banks.lock().unwrap().set("conta", 10);
        let opened = open(&mut realm, &mut s);
        assert_eq!(opened.len(), 3, "no sheet and no message when the bank pays: {opened:?}");
        assert_eq!(realm.banks.lock().unwrap().get("conta"), 7);
        realm.handle(&mut s, "EV");
        realm.banks.lock().unwrap().set("conta", 2);
        let refused = open(&mut realm, &mut s);
        assert_eq!(refused, vec![ServerMessage::DialogEnded, ServerMessage::BankCostRefused(3)]);
        assert_eq!(realm.handle(&mut s, "EMG5"), Reply::default(), "closed: nothing moves");
    }
}
