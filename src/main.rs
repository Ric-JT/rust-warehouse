use std::collections::HashMap;
use std::rc::Rc;
use std::cell::RefCell;

use crossterm;

use time::{UtcDateTime, Date};

const MAX_ROWS: usize = 5;
const MAX_SHELVES: usize = 5;
const MAX_LEVELS: usize = 5;
const MAX_ZONES: usize = 5;

type ItemId = u32;

enum Quality {
    Normal,
    Oversized(u32),
    Fragile {
        date: Date,
        max_level: u32,
    },
}

struct Item {
    id: ItemId,
    name: String,
    quantity: u32,
    quality: Quality,
    timestamp: UtcDateTime,
}

type ItemRef = Rc<RefCell<Item>>;

type Zone = Option<ItemRef>;

type Level = Vec<Zone>;

type Shelf = Vec<Level>;

type Row = Vec<Shelf>;

struct Warehouse {
    layout: Vec<Row>, // Row -> Vec<Shelf> -> Vec<Level> -> Vec<Zone> -> Option<Rc<RefCell<Item>>>
    by_id: HashMap<ItemId, Vec<ItemRef>>,
    by_name: HashMap<String, Vec<ItemRef>>,
    rr: u32, // Last index for round robin allocation
}

fn main() {
    println!("Hello, world!");
}
