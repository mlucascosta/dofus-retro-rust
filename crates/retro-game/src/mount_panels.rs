//! The mount windows (`UI_Mount`, `UI_MountStorage`, `UI_MountParkSale`, `UI_MountViewer`, `UI_MountAncestorsViewer`):
//! what the server said about the stable, the pen and the paddock sale, the lines each window shows and the clicks that
//! ask the server. A model built from the game state: no pixels; the screen draws it. Which control is which was read
//! from the names of the templates and is to be confirmed by the author.

use retro_protocol::ClientMessage as C;
use retro_protocol::ServerMessage as S;

/// The five templates of the pack these windows use. Checked against the pack by the tests.
pub const MOLDS: [&str; 5] =
    ["UI_Mount", "UI_MountStorage", "UI_MountParkSale", "UI_MountViewer", "UI_MountAncestorsViewer"];

/// The mount panel (the mount worn, with the button that rides it and the one that opens the bag of it).
pub const PANEL_MOLD: &str = "UI_Mount";
/// The stable and the pen of the paddock.
pub const STORAGE_MOLD: &str = "UI_MountStorage";
/// The sale of the paddock: the price and the two buttons.
pub const SALE_MOLD: &str = "UI_MountParkSale";
/// The description of one mount and its ancestors.
pub const VIEWER_MOLD: &str = "UI_MountViewer";
pub const ANCESTORS_MOLD: &str = "UI_MountAncestorsViewer";

/// The controls of the templates this model uses, by the name of the component.
pub const PANEL_ACTION: &str = "_btnAction";
pub const CLOSE: &str = "_btnClose";
pub const INVENTORY: &str = "_btnInventory";
pub const TITLE: &str = "_lblTitle";
pub const SALE_PRICE: &str = "_txtPrice";
pub const SALE_VALIDATE: &str = "_btnValidate";
pub const SALE_CANCEL: &str = "_btnCancel";

/// What the server said about the mounts of the stable and the pen, and the sale panel.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MountState {
    /// The stable is open (`ECK16`), until the exchange ends.
    pub open: bool,
    /// The mounts of the stable and of the pen, as the server wrote them (the packet of each mount).
    pub stable: Vec<String>,
    pub pen: Vec<String>,
    /// The last description asked (`Rd`).
    pub viewed: Option<String>,
    /// The sale panel is shown (a paddock the character owns, until `Rv`).
    pub sale_open: bool,
    /// The mount worn (`Re+`), as its packet; none after `Re-`.
    pub equipped: Option<String>,
}

/// What the sheet of a mount shows, read from its packet (`<number>:<color>:<ancestors>:<abilities>:<name>:<sex>:
/// <experience>,<floor>,<ceiling>:<level>:...:<maturity>,<max>:<energy>,<max>:<state>:<love>,<max>:...`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MountSheet {
    pub id: u32,
    pub name: String,
    pub level: u32,
    /// Experience now, where the level starts and where the next one starts.
    pub experience: (i64, i64, i64),
    pub maturity: (i64, i64),
    pub energy: (i64, i64),
    pub love: (i64, i64),
}

fn pair(field: Option<&&str>) -> (i64, i64) {
    let mut n = field.map_or("", |f| *f).split(',').map(|x| x.parse().unwrap_or(0));
    (n.next().unwrap_or(0), n.next().unwrap_or(0))
}

/// Reads the packet of a mount; none when it has no number.
pub fn sheet(packet: &str) -> Option<MountSheet> {
    let f: Vec<&str> = packet.split(':').collect();
    let exp: Vec<i64> = f.get(6)?.split(',').map(|x| x.parse().unwrap_or(0)).collect();
    Some(MountSheet {
        id: f.first()?.parse().ok()?,
        name: (*f.get(4)?).to_owned(),
        level: f.get(7).and_then(|x| x.parse().ok()).unwrap_or(0),
        experience: (
            exp.first().copied().unwrap_or(0),
            exp.get(1).copied().unwrap_or(0),
            exp.get(2).copied().unwrap_or(0),
        ),
        maturity: pair(f.get(12)),
        energy: pair(f.get(13)),
        love: pair(f.get(15)),
    })
}

/// The number a mount packet starts with.
fn number_of(packet: &str) -> &str {
    packet.split(':').next().unwrap_or("")
}

impl MountState {
    /// Keeps what a message says; true when it was about the mounts.
    pub fn apply(&mut self, message: &S) -> bool {
        match message {
            S::StableOpened(text) => {
                let (stable, pen) = text.split_once('~').unwrap_or((text, ""));
                let list = |t: &str| t.split(';').filter(|p| !p.is_empty()).map(str::to_owned).collect();
                self.open = true;
                self.stable = list(stable);
                self.pen = list(pen);
            }
            S::StableEntry { kind: '-', text } => self.stable.retain(|p| number_of(p) != text),
            S::StableEntry { text, .. } => self.stable.push(text.clone()),
            S::PenEntry { kind: '-', text } => self.pen.retain(|p| number_of(p) != text),
            S::PenEntry { text, .. } => self.pen.push(text.clone()),
            S::MountDescription(text) => self.viewed = Some(text.clone()),
            S::MountPanelClosed => self.sale_open = false,
            S::MountEquipped(text) => self.equipped = Some(text.clone()),
            S::MountOff => self.equipped = None,
            S::MountName(name) => {
                if let Some(p) = self.equipped.as_mut() {
                    let mut f: Vec<&str> = p.split(':').collect();
                    if f.len() > 4 {
                        f[4] = name;
                        *p = f.join(":");
                    }
                }
            }
            _ => return false,
        }
        true
    }

    /// The panel of the sale opens (the character stands in a paddock it owns).
    pub fn open_sale(&mut self) {
        self.sale_open = true;
    }

    /// The window closes with the exchange.
    pub fn close(&mut self) {
        self.open = false;
    }
}

/// What a click on a window does.
#[derive(Debug, Clone, PartialEq)]
pub enum Click {
    /// Closes the window (the sale asks the server with `Rv`).
    Close(Option<C>),
    /// Asks the server something.
    Ask(C),
    /// Nothing.
    None,
}

/// A mount of the stable goes to the pen (`Efp`) or one of the pen goes back (`Efg`); `id` is its number.
pub fn move_mount(to_pen: bool, id: u32) -> C {
    C::PenMove { action: if to_pen { 'p' } else { 'g' }, id }
}

/// What the sale panel does on a click of `control`: validate sells for `price` (`Rs`), cancel and close tell the server
/// the panel closed (`Rv`).
pub fn on_sale_control(control: &str, price: u32) -> Click {
    match control {
        SALE_VALIDATE => Click::Ask(C::MountSellPark(price)),
        SALE_CANCEL | CLOSE => Click::Close(Some(C::MountClosePanel)),
        _ => Click::None,
    }
}

/// The click of the buy button of the paddock (`Rb`).
pub fn buy_paddock() -> C {
    C::MountBuyPark
}

/// The click on a mount of the pen asks its description (`Rp`).
pub fn describe_in_pen(id: u32) -> C {
    C::MountDescribeInPark(id)
}

/// The click of a placed object asks to take it off (`Ro`).
pub fn remove_object(cell: i32) -> C {
    C::MountRemoveObject(cell)
}
