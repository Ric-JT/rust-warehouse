use std::collections::HashMap;
use std::rc::Rc;
use std::cell::RefCell;
use std::io::{stdout, Stdout};

use crossterm::cursor::{DisableBlinking, EnableBlinking};
use crossterm::{
    terminal::{self, Clear, ClearType},
    event::{read, Event, KeyCode, KeyEventKind},
    style::Print,
    cursor::{Show, Hide, MoveTo, MoveToNextLine},
};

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
        max_level: u32,
        date: Date,
    },
}

struct Item {
    id: ItemId,
    name: String,
    quantity: u32,
    quality: Quality,
    timestamp: UtcDateTime,
}

impl Item {
    fn new(id: ItemId, name: String, quantity: u32, quality: Quality) -> Self {
        Self {
            id,
            name,
            quantity,
            quality,
            timestamp: UtcDateTime::now(),
        }
    }
}

type ItemRef = Rc<RefCell<Item>>;

type Zone = Option<ItemRef>;

type Level = Vec<Zone>;

type Shelf = Vec<Level>;

type Row = Vec<Shelf>;

enum AllocationStrategy{
    First,
    RR,
}

enum InputType{
    Alphanumeric,
    Number,
    SignedNumber,
}

impl InputType {
    fn accepts(&self, c: char) -> bool {
        match &self {
            Self::Alphanumeric => c.is_ascii_alphanumeric(),
            Self::Number => c.is_ascii_digit(),
            Self::SignedNumber => c.is_ascii_digit() || c == '-',
        }
    }
}

enum Menu{
    Main,
    Allocation,
    NewItem,
}

impl Menu {
    fn render(self, stdout: &mut Stdout) {
        match self {
            Self::Main => {
                crossterm::execute!(
                    stdout,
                    Clear(ClearType::All),
                    Hide,
                    MoveTo(0,0),
                    Print("Warehouse Manager"),
                    MoveToNextLine(1),
                    Print("Click a number key to select an option, or esc/Q to exit"),
                    MoveToNextLine(2),
                    Print("1 - Allocate new item (first available)"),
                    MoveToNextLine(1),
                    Print("2 - Allocate new item (round robin)"),
                    MoveToNextLine(1),
                    Print("3 - Remove an item from the warehouse"),
                    MoveToNextLine(1),
                    Print("4 - Search for item by ID"),
                    MoveToNextLine(1),
                    Print("5 - Search for item by Name"),
                    MoveToNextLine(1),
                    Print("6 - Search for all stored items, sorted by Name"),
                    MoveToNextLine(1),
                    Print("7 - Search for expiration dates"),
                    MoveToNextLine(1),
                ).unwrap();
            }
            Self::Allocation => {
                todo!();
            }
            Self::NewItem => {
                crossterm::execute!(
                    stdout,
                    Clear(ClearType::All),
                    MoveTo(0,0),
                    Print("New Item"),
                    MoveToNextLine(1),
                    Print("Fill in the information, or press esc to cancel"),
                    MoveToNextLine(2),
                    Print("ID: "), //cursor at (4,3)
                    MoveToNextLine(1),
                    Print("Name: "), //cursor at (6,4)
                    MoveToNextLine(1),
                    Print("Quantity: "), //cursor at (10,5)
                    MoveToNextLine(1),
                    Print("Quality: "),
                    MoveToNextLine(1),
                ).unwrap();
            }
        }
    }
}

struct Warehouse {
    layout: Vec<Row>, // Row -> Vec<Shelf> -> Vec<Level> -> Vec<Zone> -> Option<Rc<RefCell<Item>>>
    by_id: HashMap<ItemId, Vec<ItemRef>>,
    by_name: HashMap<String, Vec<ItemRef>>,
    rr: u32, // Last index for round robin allocation
}

impl Warehouse {
    fn new() -> Self {
        let rows = (0..MAX_ROWS).map(|_|
            (0..MAX_SHELVES).map(|_|
                (0..MAX_LEVELS).map(|_|
                    (0..MAX_ZONES).map(|_| None).collect())
                .collect())
            .collect())
        .collect(); // creates nested Vec of Rows -> Shelves -> Levels -> Empty Zones (None)

        Self {
            layout: rows,
            by_id: HashMap::new(),
            by_name: HashMap::new(),
            rr: 0,
        }
    }
}

fn input_echo(stdout: &mut Stdout, column: u16, row: u16, input_type: &InputType) -> Option<String> {
    let mut input = String::new();

    crossterm::execute!(
        stdout,
        MoveTo(column, row),
        Show,
        EnableBlinking,
    ).unwrap();

    let result = loop {
        match read().unwrap() {
            Event::Key(key_event) if key_event.kind == KeyEventKind::Press => match key_event.code {
                KeyCode::Char(c) if input_type.accepts(c) => input.push(c),
                KeyCode::Backspace => { input.pop(); },
                KeyCode::Enter => break Some(input),
                KeyCode::Esc => break None,
                _ => {}
            }
            _ => {}
        }

        crossterm::execute!(
            stdout,
            MoveTo(column, row),
            Print(&input),
        ).unwrap();
    };

    crossterm::execute!(
        stdout,
        Hide,
        DisableBlinking,
    ).unwrap();

    result
}

fn new_item_menu(stdout: &mut Stdout) -> Item {
    Menu::NewItem.render(stdout);

    let id = match input_echo(stdout, 4,3,&InputType::Number) {
        Some(id) => id.parse().unwrap(),
        None => todo!(),
    };
    let name = match input_echo(stdout, 6, 4, &InputType::Alphanumeric) {
        Some(name) => name,
        None => todo!(),
    };
    let quantity = match input_echo(stdout, 10, 5,&InputType::Number) {
        Some(quantity) => quantity.parse().unwrap(),
        None => todo!(),
    };

    crossterm::execute!(
        stdout,
        MoveTo(9,6),
        Print("(N)ormal, (O)versized or (F)ragile")
    ).unwrap();

    let quality = loop {
        match read().unwrap() {
            Event::Key(key_event) if key_event.kind == KeyEventKind::Press => match key_event.code {
                KeyCode::Char('n') => break Quality::Normal,
                KeyCode::Char('o') => {
                    crossterm::execute!(
                        stdout,
                        MoveTo(0,7),
                        Print("Size of Oversized Item: "),
                    ).unwrap();

                    let item_size = match input_echo(stdout, 24,7, &InputType::Number) {
                        Some(item_size) => item_size.parse().unwrap(),
                        None => todo!(),
                    };

                    break Quality::Oversized(item_size);
                }
                KeyCode::Char('f') => {
                    crossterm::execute!(
                        stdout,
                        MoveTo(0,7),
                        Print("Max Level of Fragile Item: "),
                        MoveToNextLine(1),
                        Print("Expiration Date: (WIP)")
                    ).unwrap();

                    let max_level = match input_echo(stdout, 27, 7, &InputType::Number) {
                        Some(max_level) => max_level.parse().unwrap(),
                        None => todo!(),
                    };

                    break Quality::Fragile {
max_level,
                        date: UtcDateTime::now().date(), // TODO: Add logic to ask for expiration date
                                            }
                }
                _ => {}
            }
            _ => {}
        }
    };

    Item::new(id, name, quantity, quality)
}

fn allocation_menu(stdout: &mut Stdout, warehouse: &mut Warehouse, strategy: AllocationStrategy) {
    let new_item = new_item_menu(stdout);
}

fn main_menu(stdout: &mut Stdout, warehouse: &mut Warehouse) {
    Menu::Main.render(stdout);

    loop {
        match read().unwrap() {
            Event::Key(key_event) if key_event.kind == KeyEventKind::Press => {
                match key_event.code {
                    KeyCode::Char('1') => {
                        allocation_menu(stdout, warehouse, AllocationStrategy::First);
                        Menu::Main.render(stdout);
                    }
                    KeyCode::Char('2') => {
                        allocation_menu(stdout, warehouse, AllocationStrategy::RR);
                        Menu::Main.render(stdout);
                    }
                    KeyCode::Char('3') => todo!(),
                    KeyCode::Char('4') => todo!(),
                    KeyCode::Char('5') => todo!(),
                    KeyCode::Char('6') => todo!(),
                    KeyCode::Char('7') => todo!(),
                    KeyCode::Char('q') | KeyCode::Esc => return,
                    _ => {}
                }
            }
            _ => {}
        }
    }
}

fn main() {
    let mut warehouse = Warehouse::new();

    let mut stdout = stdout();

    terminal::enable_raw_mode().unwrap();

    main_menu(&mut stdout, &mut warehouse);

    terminal::disable_raw_mode().unwrap();
}
