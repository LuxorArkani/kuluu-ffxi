//! The shop of a guild: the packets that the server sends for it, and the state that they give.
//!
//! A guild shop is open only at some hours. It has a limited stock, and it buys only the items
//! that it also sells. The client asks for the two lists after the server opened the shop. The
//! offsets here are in the body of a packet, which starts after the 4 bytes of the header.

use kuluu_snapshot::{GuildItem, GuildShop, GuildTrade};

const OPEN_STATE_OFFSET: usize = 0;
const OPEN_TIME_OFFSET: usize = 4;
const OPEN_STATE_OPEN: u8 = 0;
const OPEN_STATE_HOLIDAY: u8 = 2;
/// Each of these bits is one hour of the day in which the shop is open.
const OPEN_HOURS_MASK: u32 = 0x00FF_FFFF;
const HOURS_IN_A_DAY: u32 = 24;
/// The shop closed while the player had it open. The client shows no message.
const OPEN_QUIET_FLAG: u32 = 0x8000_0000;

const LIST_ROW_SIZE: usize = 8;
const LIST_ROWS: usize = 30;
const LIST_COUNT_OFFSET: usize = LIST_ROWS * LIST_ROW_SIZE;
const LIST_PAGE_OFFSET: usize = LIST_COUNT_OFFSET + 1;
const LIST_PAGE_MASK: u8 = 0x3F;
/// The server sets this bit of a price to hide the item in the retail menu. The shop buys the
/// item all the same.
const LIST_HIDDEN_FLAG: u32 = 0x8000_0000;

const TRADE_SIZE: usize = 4;

const WEEKDAYS: [&str; 8] = [
    "Firesday",
    "Earthsday",
    "Watersday",
    "Windsday",
    "Iceday",
    "Lightningday",
    "Lightsday",
    "Darksday",
];

/// What GP_SERV_COMMAND_GUILD_OPEN says.
/// vendor/server/src/map/packets/s2c/0x086_guild_open.cpp
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Opening {
    Open,
    /// The shop is closed. It is open from the first hour until the second hour.
    Closed {
        from: u32,
        until: u32,
    },
    /// The shop closed while the player had it open.
    JustClosed,
    /// The shop is closed on this day of the week.
    Holiday {
        weekday: u32,
    },
}

impl Opening {
    /// The line that the player reads when the shop is not open.
    pub fn notice(self) -> Option<String> {
        match self {
            Opening::Open => None,
            Opening::Closed { from, until } => Some(format!(
                "The guild shop is closed. It is open from {from}:00 until {until}:00."
            )),
            Opening::JustClosed => Some("The guild shop closes now.".to_string()),
            Opening::Holiday { weekday } => Some(match WEEKDAYS.get(weekday as usize) {
                Some(day) => format!("The guild shop is closed on {day}."),
                None => "The guild shop is closed today.".to_string(),
            }),
        }
    }
}

pub fn decode_opening(body: &[u8]) -> Option<Opening> {
    let state = *body.get(OPEN_STATE_OFFSET)?;
    let time = u32::from_le_bytes(
        body.get(OPEN_TIME_OFFSET..OPEN_TIME_OFFSET + 4)?
            .try_into()
            .ok()?,
    );
    Some(match state {
        OPEN_STATE_OPEN => Opening::Open,
        OPEN_STATE_HOLIDAY => Opening::Holiday { weekday: time },
        _ if time & OPEN_QUIET_FLAG != 0 => Opening::JustClosed,
        _ => {
            let hours = time & OPEN_HOURS_MASK;
            Opening::Closed {
                from: hours.trailing_zeros().min(HOURS_IN_A_DAY),
                until: u32::BITS - hours.leading_zeros(),
            }
        }
    })
}

/// One page of the stock, or of the items that the shop buys.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListPage {
    first: bool,
    items: Vec<GuildItem>,
}

/// vendor/server/src/map/packets/s2c/0x083_guild_buylist.cpp, 0x085_guild_selllist.cpp
pub fn decode_list(body: &[u8]) -> Option<ListPage> {
    let count = usize::from(*body.get(LIST_COUNT_OFFSET)?).min(LIST_ROWS);
    let page = *body.get(LIST_PAGE_OFFSET)? & LIST_PAGE_MASK;
    let items = body
        .chunks_exact(LIST_ROW_SIZE)
        .take(count)
        .map(|row| GuildItem {
            item_no: u16::from_le_bytes([row[0], row[1]]),
            count: row[2],
            max: row[3],
            price: u32::from_le_bytes([row[4], row[5], row[6], row[7]]) & !LIST_HIDDEN_FLAG,
        })
        .filter(|item| item.item_no != 0)
        .collect();
    Some(ListPage {
        first: page == 0,
        items,
    })
}

/// Puts a page in the list. The first page replaces the list.
pub fn merge_page(list: &mut Vec<GuildItem>, page: ListPage) {
    if page.first {
        list.clear();
    }
    list.extend(page.items);
}

/// The answer to a purchase or to a sale.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Answer {
    item_no: u16,
    /// The stock that the shop has now.
    count: u8,
    /// The quantity that moved. A negative number is a code of the server.
    moved: i8,
}

/// vendor/server/src/map/packets/s2c/0x082_guild_buy.cpp, 0x084_guild_sell.cpp
pub fn decode_answer(body: &[u8]) -> Option<Answer> {
    let body = body.get(..TRADE_SIZE)?;
    Some(Answer {
        item_no: u16::from_le_bytes([body[0], body[1]]),
        count: body[2],
        moved: i8::from_le_bytes([body[3]]),
    })
}

impl Answer {
    /// The server refused all of it.
    pub fn refused(self) -> bool {
        self.item_no == 0
    }

    /// Puts the new stock in the two lists and keeps the result for the window.
    pub fn apply(self, shop: &mut GuildShop, sale: bool) {
        let GuildShop { stock, wanted, .. } = shop;
        for item in stock.iter_mut().chain(wanted.iter_mut()) {
            if item.item_no == self.item_no {
                item.count = self.count;
            }
        }
        shop.trades = shop.trades.wrapping_add(1);
        shop.last_trade = GuildTrade {
            sale,
            item_no: self.item_no,
            // A sale of less than the player offered has a code in the place of the quantity.
            quantity: u8::try_from(self.moved).ok(),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const IRON_ORE: u16 = 643;
    const IRON_INGOT: u16 = 651;

    fn opening(state: u8, time: u32) -> Opening {
        let mut body = vec![state, 0, 0, 0];
        body.extend_from_slice(&time.to_le_bytes());
        decode_opening(&body).expect("the body is complete")
    }

    fn list(page: u8, rows: &[(u16, u8, u8, u32)]) -> ListPage {
        let mut body = vec![0u8; LIST_PAGE_OFFSET + 1];
        for (row, (item_no, count, max, price)) in body.chunks_exact_mut(LIST_ROW_SIZE).zip(rows) {
            row[0..2].copy_from_slice(&item_no.to_le_bytes());
            row[2] = *count;
            row[3] = *max;
            row[4..8].copy_from_slice(&price.to_le_bytes());
        }
        body[LIST_COUNT_OFFSET] = rows.len() as u8;
        body[LIST_PAGE_OFFSET] = page;
        decode_list(&body).expect("the body is complete")
    }

    #[test]
    fn a_closed_shop_tells_its_hours() {
        let eight_to_twenty_three = ((1 << 15) - 1) << 8;
        let closed = opening(1, eight_to_twenty_three);
        assert_eq!(closed, Opening::Closed { from: 8, until: 23 });
        assert_eq!(
            closed.notice().as_deref(),
            Some("The guild shop is closed. It is open from 8:00 until 23:00.")
        );
        assert_eq!(
            opening(1, eight_to_twenty_three | OPEN_QUIET_FLAG),
            Opening::JustClosed
        );
        assert_eq!(opening(0, OPEN_HOURS_MASK).notice(), None);
        assert_eq!(
            opening(2, 4).notice().as_deref(),
            Some("The guild shop is closed on Iceday.")
        );
    }

    #[test]
    fn the_first_page_replaces_the_list_and_the_next_page_is_added() {
        let mut items = vec![GuildItem::default()];
        merge_page(&mut items, list(0x40, &[(IRON_ORE, 180, 240, 675)]));
        merge_page(
            &mut items,
            list(0x81, &[(IRON_INGOT, 36, 240, 3_000 | LIST_HIDDEN_FLAG)]),
        );
        assert_eq!(
            items,
            vec![
                GuildItem {
                    item_no: IRON_ORE,
                    count: 180,
                    max: 240,
                    price: 675
                },
                GuildItem {
                    item_no: IRON_INGOT,
                    count: 36,
                    max: 240,
                    price: 3_000
                },
            ]
        );
    }

    #[test]
    fn an_answer_changes_the_stock_of_the_two_lists() {
        let item = GuildItem {
            item_no: IRON_ORE,
            count: 180,
            max: 240,
            price: 675,
        };
        let mut shop = GuildShop {
            stock: vec![item],
            wanted: vec![item],
            ..Default::default()
        };
        let [low, high] = IRON_ORE.to_le_bytes();
        let bought = decode_answer(&[low, high, 168, 12]).unwrap();
        bought.apply(&mut shop, false);
        assert_eq!((shop.stock[0].count, shop.wanted[0].count), (168, 168));
        assert_eq!(shop.trades, 1);
        assert_eq!(shop.last_trade.quantity, Some(12));

        let refused = decode_answer(&[0, 0, 0, 0xFC]).unwrap();
        assert!(refused.refused());
        refused.apply(&mut shop, true);
        assert_eq!(shop.stock[0].count, 168);
        assert_eq!(shop.last_trade.quantity, None);
    }
}
