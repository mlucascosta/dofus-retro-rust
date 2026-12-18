//! The public workshop and the book of artisans (spec 41 §33): `EW+` shows the jobs of the character in the book, `EW-`
//! takes them off it, and `EJF<job>` lists the connected artisans of one job.

use super::merchant::texts;
use super::*;

/// The skills of the magic jobs, joined as the book shows them; the other jobs show none.
fn job_actions(job: u32) -> &'static str {
    match job {
        62 => "163;164",
        63 => "169;168",
        64 => "165;166;167",
        45 => "116",
        46 => "117",
        67 => "115",
        43 => "1",
        44 => "113",
        48 => "118",
        49 => "119",
        50 => "120",
        _ => "",
    }
}

/// The maps of the public workshops: an artisan on one of them is at work.
const WORKSHOP_MAPS: [u32; 2] = [8731, 8732];

impl Session {
    /// `EW+` / `EW-`: opens or closes the public workshop of the character. Each job it knows is put on (`Ej+<job>`) or off
    /// (`Ej-<job>`) the book, then `EW+` and `EW+<id>|<skills of its jobs>` (`EW-` and `EW-<id>`).
    pub(super) fn public_mode(&mut self, on: bool, world: &mut World) -> Reply {
        let Some(id) = self.selected else { return Reply::default() };
        world.presence.merchants.set_public(id.0, on);
        crate::persist::save_workshops(world);
        let sign = if on { '+' } else { '-' };
        let jobs: Vec<u32> = world.gathering.jobs.saved(id.0).into_iter().map(|(job, _)| job).collect();
        let mut messages: Vec<ServerMessage> =
            jobs.iter().map(|job| ServerMessage::BookJob(format!("{sign}{job}"))).collect();
        messages.push(ServerMessage::PublicMode(sign.to_string()));
        messages.push(ServerMessage::PublicMode(if on {
            let skills: Vec<&str> = jobs.iter().map(|job| job_actions(*job)).collect();
            format!("+{}|{}", id.0, skills.join(";"))
        } else {
            format!("-{}", id.0)
        }));
        Reply { messages, close: false }
    }

    /// `EJF<job>`: the artisans in the game with their workshop open and that job: one `EJ+` line each. A notice when there
    /// is none.
    pub(super) fn book_search(&mut self, job: u32, world: &mut World) -> Reply {
        if self.selected.is_none() {
            return Reply::default();
        }
        let mut messages = Vec::new();
        for (_, id, name, map) in world.presence.playing() {
            let level = world.gathering.jobs.level(id.0, job);
            if level == 0 || !world.presence.merchants.is_public(id.0) {
                continue;
            }
            let Some(c) = world.characters.get(id) else { continue };
            let at_work = u8::from(WORKSHOP_MAPS.contains(&map));
            let colors = format!("{},{},{}", c.colors[0].decimal(), c.colors[1].decimal(), c.colors[2].decimal());
            messages.push(ServerMessage::BookEntry(format!(
                "+{job};{};{name};{level};{map};{at_work};{};{};{colors};;0,0",
                id.0, c.breed.0, c.gender
            )));
        }
        if messages.is_empty() {
            messages.push(ServerMessage::ServerNotice(texts::NO_ARTISAN.into()));
        }
        Reply { messages, close: false }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::test_support::*;

    #[test]
    fn the_public_workshop_puts_the_jobs_of_the_character_in_the_book_and_takes_them_out() {
        let (mut realm, mut s) = shop_realm(0);
        realm.gathering.jobs.learn(1, 43, 20, 0);
        realm.gathering.jobs.learn(1, 11, 5, 0);
        let on = realm.handle(&mut s, "EW+").messages;
        assert_eq!(
            on,
            vec![
                ServerMessage::BookJob("+11".into()),
                ServerMessage::BookJob("+43".into()),
                ServerMessage::PublicMode("+".into()),
                ServerMessage::PublicMode("+1|;1".into()),
            ],
            "the skills of the magic job, none for the other"
        );
        assert!(realm.presence.merchants.is_public(1));
        let off = realm.handle(&mut s, "EW-").messages;
        assert_eq!(off[2], ServerMessage::PublicMode("-".into()));
        assert_eq!(off[3], ServerMessage::PublicMode("-1".into()));
        assert!(!realm.presence.merchants.is_public(1));
    }

    #[test]
    fn the_public_workshop_survives_a_restart() {
        let (mut realm, mut s) = shop_realm(0);
        let store = with_store(&mut realm);
        realm.handle(&mut s, "EW+");
        let loaded = crate::persist::testing::reload(&store);
        assert_eq!(loaded.workshops, vec![1]);
        let merchants = crate::merchants::Merchants::default().with_public(&loaded.workshops);
        assert!(merchants.is_public(1));
        realm.handle(&mut s, "EW-");
        assert!(crate::persist::testing::reload(&store).workshops.is_empty());
    }

    #[test]
    fn the_book_lists_the_connected_artisans_with_their_workshop_open_and_the_job() {
        let (mut realm, mut a, _b, _rx_a, _rx_b) = two_traders(0);
        realm.gathering.jobs.learn(2, 11, 33, 0);
        assert_eq!(
            realm.handle(&mut a, "EJF11").messages,
            vec![ServerMessage::ServerNotice(texts::NO_ARTISAN.into())],
            "the workshop is closed"
        );
        realm.presence.merchants.set_public(2, true);
        let found = realm.handle(&mut a, "EJF11").messages;
        assert_eq!(found, vec![ServerMessage::BookEntry("+11;2;Breeze;33;1001;0;2;0;-1,-1,-1;;0,0".into())]);
        assert_eq!(
            realm.handle(&mut a, "EJF12").messages,
            vec![ServerMessage::ServerNotice(texts::NO_ARTISAN.into())],
            "another job"
        );
    }
}
