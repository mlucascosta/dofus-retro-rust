//! Small state kept apart from the player tables: the chat channels (spec 41 §4f), the shortcut bar (§33), the options
//! of the jobs (`JO`, spec 45 §15) and the open public workshops (§33) of each character, and the sales that make the
//! average price of the markets (§32). The `put_*` calls of [`crate::Store`] rewrite their table in one transaction,
//! only the rows that changed.

use crate::codec::{Reader, Writer};
use redb::TableDefinition;

/// Keyed by the number of the character (format 12).
pub(crate) const CHANNELS: TableDefinition<u64, &[u8]> = TableDefinition::new("channels");
pub(crate) const SHORTCUTS: TableDefinition<u64, &[u8]> = TableDefinition::new("shortcuts");
pub(crate) const JOB_OPTIONS: TableDefinition<u64, &[u8]> = TableDefinition::new("job_options");
pub(crate) const WORKSHOPS: TableDefinition<u64, &[u8]> = TableDefinition::new("workshops");
/// Keyed by the model of the object.
pub(crate) const SALES: TableDefinition<u64, &[u8]> = TableDefinition::new("market_sales");

const NEWEST: u8 = 1;

/// The channels a character listens to, as the symbols in the order they were turned on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelsRow {
    pub character: i64,
    pub channels: String,
}

/// The places of the shortcut bar of a character: `(place, model, effects)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShortcutsRow {
    pub character: i64,
    pub places: Vec<(u32, u32, String)>,
}

/// The options of the jobs of a character: `(job, options, public places)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobOptionsRow {
    pub character: i64,
    pub jobs: Vec<(u32, u32, u32)>,
}

/// What the market sold of one model: the units and the kamas paid for them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SaleRow {
    pub model: u32,
    pub units: u64,
    pub kamas: u64,
}

pub(crate) fn encode_channels(c: &ChannelsRow) -> Vec<u8> {
    let mut w = Writer::new(NEWEST);
    w.text(&c.channels);
    w.finish()
}

pub(crate) fn decode_channels(character: u64, bytes: &[u8]) -> Result<ChannelsRow, String> {
    let (mut r, _) = Reader::new("channels", bytes, NEWEST)?;
    let channels = r.text()?;
    r.done("channels")?;
    Ok(ChannelsRow { character: character as i64, channels })
}

pub(crate) fn encode_shortcuts(s: &ShortcutsRow) -> Vec<u8> {
    let mut w = Writer::new(NEWEST);
    w.list(&s.places, |w, (place, model, effects)| {
        w.u32(*place).u32(*model).text(effects);
    });
    w.finish()
}

pub(crate) fn decode_shortcuts(character: u64, bytes: &[u8]) -> Result<ShortcutsRow, String> {
    let (mut r, _) = Reader::new("shortcuts", bytes, NEWEST)?;
    let places = r.list(|r| Ok((r.u32()?, r.u32()?, r.text()?)))?;
    r.done("shortcuts")?;
    Ok(ShortcutsRow { character: character as i64, places })
}

pub(crate) fn encode_job_options(j: &JobOptionsRow) -> Vec<u8> {
    let mut w = Writer::new(NEWEST);
    w.list(&j.jobs, |w, (job, options, slots)| {
        w.u32(*job).u32(*options).u32(*slots);
    });
    w.finish()
}

pub(crate) fn decode_job_options(character: u64, bytes: &[u8]) -> Result<JobOptionsRow, String> {
    let (mut r, _) = Reader::new("job_options", bytes, NEWEST)?;
    let jobs = r.list(|r| Ok((r.u32()?, r.u32()?, r.u32()?)))?;
    r.done("job_options")?;
    Ok(JobOptionsRow { character: character as i64, jobs })
}

/// An open workshop has no data besides the key: the record is its version only.
pub(crate) fn encode_workshop() -> Vec<u8> {
    Writer::new(NEWEST).finish()
}

pub(crate) fn decode_workshop(bytes: &[u8]) -> Result<(), String> {
    let (r, _) = Reader::new("workshops", bytes, NEWEST)?;
    r.done("workshops")
}

pub(crate) fn encode_sale(s: &SaleRow) -> Vec<u8> {
    let mut w = Writer::new(NEWEST);
    w.u64(s.units).u64(s.kamas);
    w.finish()
}

pub(crate) fn decode_sale(model: u64, bytes: &[u8]) -> Result<SaleRow, String> {
    let (mut r, _) = Reader::new("market_sales", bytes, NEWEST)?;
    let row = SaleRow {
        model: u32::try_from(model).map_err(|_| "market_sales: model out of range".to_owned())?,
        units: r.u64()?,
        kamas: r.u64()?,
    };
    r.done("market_sales")?;
    Ok(row)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Store;

    #[test]
    fn channels_are_written_read_and_changed() {
        let store = Store::in_memory().unwrap();
        let rows = [
            ChannelsRow { character: 3, channels: "i*#".into() },
            ChannelsRow { character: 4, channels: String::new() },
        ];
        assert_eq!(store.put_channels(&rows).unwrap(), 2);
        assert_eq!(store.load().unwrap().channels, rows.to_vec());
        assert_eq!(store.put_channels(&rows).unwrap(), 0, "equal rows are not written");
        assert_eq!(store.put_channels(&rows[..1]).unwrap(), 1);
    }

    #[test]
    fn shortcuts_are_written_read_and_an_empty_bar_has_no_row() {
        let store = Store::in_memory().unwrap();
        let row = ShortcutsRow { character: 3, places: vec![(2, 9101, "7e#1".into()), (9, 9102, String::new())] };
        assert_eq!(store.put_shortcuts(std::slice::from_ref(&row)).unwrap(), 1);
        assert_eq!(store.load().unwrap().shortcuts, vec![row.clone()]);
        assert_eq!(store.put_shortcuts(std::slice::from_ref(&row)).unwrap(), 0);
        assert_eq!(store.put_shortcuts(&[ShortcutsRow { character: 3, places: Vec::new() }]).unwrap(), 1);
        assert!(store.load().unwrap().shortcuts.is_empty());
    }

    #[test]
    fn job_options_are_written_read_and_removed() {
        let store = Store::in_memory().unwrap();
        let row = JobOptionsRow { character: 5, jobs: vec![(2, 3, 4), (24, 0, 1)] };
        assert_eq!(store.put_job_options(std::slice::from_ref(&row)).unwrap(), 1);
        assert_eq!(store.load().unwrap().job_options, vec![row.clone()]);
        assert_eq!(store.put_job_options(&[row]).unwrap(), 0);
        assert_eq!(store.put_job_options(&[]).unwrap(), 1);
    }

    #[test]
    fn open_workshops_are_written_read_and_closed() {
        let store = Store::in_memory().unwrap();
        assert_eq!(store.put_workshops(&[3, 8]).unwrap(), 2);
        assert_eq!(store.load().unwrap().workshops, vec![3, 8]);
        assert_eq!(store.put_workshops(&[3, 8]).unwrap(), 0);
        assert_eq!(store.put_workshops(&[8]).unwrap(), 1);
        assert_eq!(store.load().unwrap().workshops, vec![8]);
    }

    #[test]
    fn market_sales_are_written_read_and_changed() {
        let store = Store::in_memory().unwrap();
        let row = SaleRow { model: 9101, units: 11, kamas: 300 };
        assert_eq!(store.put_sales(&[row]).unwrap(), 1);
        assert_eq!(store.load().unwrap().sales, vec![row]);
        assert_eq!(store.put_sales(&[row]).unwrap(), 0);
        assert_eq!(store.put_sales(&[SaleRow { units: 12, kamas: 350, ..row }]).unwrap(), 1);
    }

    #[test]
    fn the_nickname_and_the_question_of_an_account_are_kept() {
        let store = Store::in_memory().unwrap();
        let hash = crate::password::hash("password").unwrap();
        store
            .put_accounts(&[crate::Account {
                name: "conta".into(),
                password_hash: hash.clone(),
                nickname: String::new(),
                question: String::new(),
                answer: String::new(),
                points: 0,
            }])
            .unwrap();
        assert!(store.set_account_nickname("conta", "Nick").unwrap());
        assert!(store.set_account_question("conta", "pergunta").unwrap());
        assert!(!store.set_account_nickname("outra", "X").unwrap(), "no account, no row");
        let account = store.load().unwrap().accounts.remove(0);
        assert_eq!(
            (account.password_hash, account.nickname, account.question),
            (hash, "Nick".into(), "pergunta".into())
        );
    }

    #[test]
    fn the_answer_and_the_points_of_an_account_are_kept_and_read_alone() {
        let store = Store::in_memory().unwrap();
        let hash = crate::password::hash("password").unwrap();
        let account = crate::Account {
            name: "conta".into(),
            password_hash: hash,
            nickname: "Nick".into(),
            question: "pergunta".into(),
            answer: String::new(),
            points: 0,
        };
        store.put_accounts(&[account]).unwrap();
        assert!(store.set_account_answer("conta", "resposta").unwrap());
        assert!(store.set_account_points("conta", 120).unwrap());
        assert!(!store.set_account_points("outra", 1).unwrap(), "no account, no row");
        assert_eq!(store.account_secrets("conta").unwrap(), Some(("resposta".into(), 120)));
        assert_eq!(store.account_secrets("outra").unwrap(), None);
        let loaded = store.load().unwrap().accounts.remove(0);
        assert_eq!((loaded.question, loaded.answer, loaded.points), ("pergunta".into(), "resposta".into(), 120));
    }

    #[test]
    fn damaged_records_are_refused() {
        let channels = encode_channels(&ChannelsRow { character: 1, channels: "i*".into() });
        assert!(decode_channels(1, &channels[..channels.len() - 1]).is_err());
        let sale = encode_sale(&SaleRow { model: 1, units: 2, kamas: 3 });
        assert!(decode_sale(1, &sale[..sale.len() - 2]).is_err());
        let mut extra = sale.clone();
        extra.push(0);
        assert!(decode_sale(1, &extra).unwrap_err().contains("left over"));
        let mut extra = encode_workshop();
        extra.push(0);
        assert!(decode_workshop(&extra).is_err());
        let jobs = encode_job_options(&JobOptionsRow { character: 1, jobs: vec![(1, 2, 3)] });
        assert!(decode_job_options(1, &jobs[..jobs.len() - 1]).is_err());
        let bar = encode_shortcuts(&ShortcutsRow { character: 1, places: vec![(1, 2, "x".into())] });
        assert!(decode_shortcuts(1, &bar[..bar.len() - 1]).is_err());
    }
}
