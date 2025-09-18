use std::io::{Stdout};

use crate::warehouse::{AllocationStrategy, Item, Quality, SearchType, Warehouse, WarehouseCoords};

use time::{Date, Duration, format_description::well_known::Iso8601};
use crossterm::{
    terminal::{Clear, ClearType},
    event::{read, Event, KeyCode, KeyEventKind},
    style::Print,
    cursor::{Show, Hide, MoveTo, MoveToNextLine, DisableBlinking, EnableBlinking},
};

enum Warning{
    UserCancel,
    WarehouseFull,
    DateInputError,
    UnexistentItem
}

impl Warning {
    fn render(self, stdout: &mut Stdout) {
        let warning = match self {
            Warning::UserCancel => "Operation cancelled by user",
            Warning::WarehouseFull => "Warehouse could not find a valid spot",
            Warning::DateInputError => "Error in date input",
            Warning::UnexistentItem => "Tried to remove item that doesn't exist",
        };


        crossterm::execute!(
            stdout,
            Clear(ClearType::All),
            MoveTo(0,0),
            Print(warning),
            MoveToNextLine(1),
            Print("Press esc or enter to continue"),
        ).unwrap();

        wait_for_keypress(vec![KeyCode::Esc, KeyCode::Enter]);
    }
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

fn input_with_echo(stdout: &mut Stdout, column: u16, row: u16, input_type: &InputType) -> Option<String> {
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
                KeyCode::Enter => {
                    if input.is_empty() { break None }
                    else { break Some(input) }
                }
                KeyCode::Esc => break None,
                _ => {}
            }
            _ => {}
        }

        crossterm::execute!(
            stdout,
            MoveTo(column, row),
            Clear(ClearType::UntilNewLine),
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

fn wait_for_keypress(valid_keys: Vec<KeyCode>) {
    loop {
        match read().unwrap() {
            Event::Key(key_event) if key_event.kind == KeyEventKind::Press => {
                if valid_keys.contains(&key_event.code) { return }
            }
            _ => {}
        }
    }
}

enum Menu {
    Main,
    NewItem,
    SearchItem,
    RemoveItem,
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
            Self::SearchItem => {
                crossterm::execute!(
                    stdout,
                    Clear(ClearType::All),
                    MoveTo(0,0),
                    Print("Search Item by "), //cursor at (15,0)
                    MoveToNextLine(1),
                    Print("Fill in the information, or press esc to cancel"),
                    MoveToNextLine(2),
                    Print("    : "), //cursor at (6,3)
                ).unwrap();
            }
            Self::RemoveItem => {
                crossterm::execute!(
                    stdout,
                    Clear(ClearType::All),
                    MoveTo(0,0),
                    Print("Remove Item"),
                    MoveToNextLine(1),
                    Print("Fill in the information, or press esc to cancel"),
                    MoveToNextLine(2),
                    Print("Flattened Index: "), //cursor at (17,3)
                ).unwrap();
            }
        }
    }
}

fn new_item_menu(stdout: &mut Stdout) -> Option<Item> {
    Menu::NewItem.render(stdout);

    let id = match input_with_echo(stdout, 4,3,&InputType::Number) {
        Some(id) => id.parse().unwrap(),
        None => return None,
    };
    let name = match input_with_echo(stdout, 6, 4, &InputType::Alphanumeric) {
        Some(name) => name,
        None => return None,
    };
    let quantity = match input_with_echo(stdout, 10, 5,&InputType::Number) {
        Some(quantity) => quantity.parse().unwrap(),
        None => return None,
    };

    crossterm::execute!(
        stdout,
        MoveTo(9,6),
        Print("(N)ormal, (O)versized or (F)ragile"),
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

                    let item_size = match input_with_echo(stdout, 24,7, &InputType::Number) {
                        Some(item_size) => item_size.parse().unwrap(),
                        None => return None,
                    };

                    break Quality::Oversized(item_size);
                }
                KeyCode::Char('f') => {
                    crossterm::execute!(
                        stdout,
                        MoveTo(0,7),
                        Print("Max Level of Fragile Item: "),
                        MoveToNextLine(1),
                        Print("Expiration Date (YYYY-MM-DD): ")
                    ).unwrap();

                    let max_level = match input_with_echo(stdout, 27, 7, &InputType::Number) {
                        Some(max_level) => max_level.parse().unwrap(),
                        None => return None,
                    };

                    let date = match input_with_echo(stdout, 30, 8, &InputType::SignedNumber) {
                        Some(input) => {
                            match Date::parse(&input, &Iso8601::DATE) {
                                Ok(date) => date + Duration::days(3),
                                Err(..) => {
                                    Warning::DateInputError.render(stdout);
                                    return new_item_menu(stdout);
                                }
                            }
                        },
                        None => return None,
                    };

                    break Quality::Fragile {
                        max_level,
                        date,
                    }
                }
                _ => {}
            }
            _ => {}
        }
    };

    Some(Item::new(id, name, quantity, quality))
}

fn allocate_new_item(stdout: &mut Stdout, warehouse: &mut Warehouse, strategy: AllocationStrategy) {
    let mut new_item = match new_item_menu(stdout) {
        Some(item) => item,
        None => {
            Warning::UserCancel.render(stdout);
            return;
        }
    };

    match warehouse.find_valid_spot(&new_item, strategy) {
        None => {
            Warning::WarehouseFull.render(stdout);
            return;
        },
        Some(coords) => {
            new_item.set_coords(coords);
            warehouse.add_item(new_item);
        }
    }
}

fn search_item(stdout: &mut Stdout, warehouse: &Warehouse, search_type: SearchType) {
    Menu::SearchItem.render(stdout);

    let query = match search_type {
        SearchType::ID => {
            crossterm::execute!(
                stdout,
                MoveTo(15,0),
                Print("ID"),
                MoveTo(0,3),
                Print("  ID"),
                MoveTo(6,3),
            ).unwrap();
            input_with_echo(stdout, 6, 3, &InputType::SignedNumber)
        },
        SearchType::Name => {
            crossterm::execute!(
                stdout,
                MoveTo(15,0),
                Print("Name"),
                MoveTo(0,3),
                Print("Name"),
                MoveTo(6,3),
            ).unwrap();
            input_with_echo(stdout, 6, 3, &InputType::Alphanumeric)
        },
    };

    if query.is_none() {
        Warning::UserCancel.render(stdout);
        return
    }
    
    let query = query.unwrap();

    let results = warehouse.search_item(search_type, query);

    crossterm::execute!(
        stdout,
        MoveTo(0,4),
    ).unwrap();

    match results {
        None => {
            crossterm::execute!(
                stdout,
                MoveToNextLine(1),
                Print("No matching items found!"),
            ).unwrap();
        },
        Some(results) => {
            for result in results {
                let ( r, s, l, z ) = result.get_coords_tuple().unwrap();
                let (id, name, quantity, quality, size, timestamp) = result.fields_to_string();
                crossterm::execute!(
                    stdout,
                    MoveToNextLine(1),
                    Print(format!("ID: {id}, Name: {name}, Quantity: {quantity}, Quality: {quality}, Size: {size}, Timestamp: {timestamp}")),
                    MoveToNextLine(1),
                    Print(format!("Row: {r}, Shelf: {s}, Level: {l}, Zone: {z}")),
                ).unwrap();
            }
        },
    }

    wait_for_keypress(vec![KeyCode::Esc]);
}

fn remove_item(stdout: &mut Stdout, warehouse: &mut Warehouse) {
    Menu::RemoveItem.render(stdout);

    let input = input_with_echo(stdout, 17, 3, &InputType::Number);

    match input {
        None => panic!(),
        Some(input) => {
            let input = input.parse().unwrap();
            let coords = WarehouseCoords::from_flattened(input);
            if let None = warehouse.remove_item(coords) {
                Warning::UnexistentItem.render(stdout)
            }
        }
    }
}

fn display_sorted_items(stdout: &mut Stdout, warehouse: &Warehouse) {
    crossterm::execute!(
        stdout,
        Clear(ClearType::All),
        MoveTo(0,0),
        Print("Sorted List of Items in the Warehouse"),
        MoveToNextLine(1),
        Print("Press esc when finished"),
        MoveToNextLine(1),
    ).unwrap();

    for (_, vec_item) in warehouse.get_sorted_list().iter() {
        for item in vec_item {
                let (r, s, l, z) = item.get_coords_tuple().unwrap();
                let (id, name, quantity, quality, size, timestamp) = item.fields_to_string();
                crossterm::execute!(
                    stdout,
                    MoveToNextLine(1),
                    Print(format!("ID: {id}, Name: {name}, Quantity: {quantity}, Quality: {quality}, Size: {size}, Timestamp: {timestamp}")),
                    MoveToNextLine(1),
                    Print(format!("Row: {r}, Shelf: {s}, Level: {l}, Zone: {z}")),
                ).unwrap();
        }
    }

    wait_for_keypress(vec![KeyCode::Esc]);
}

fn display_items_near_expiration(stdout: &mut Stdout, warehouse: &Warehouse) {
    crossterm::execute!(
        stdout,
        Clear(ClearType::All),
        MoveTo(0,0),
        Print("Date to check for items close to expiration (<3 days): "), //cursor at (55,0)
        MoveToNextLine(1),
        Print("Press esc when finished"),
    ).unwrap();

    let date_limit = match input_with_echo(stdout, 55, 0, &InputType::SignedNumber) {
        Some(input) => {
            match Date::parse(&input, &Iso8601::DATE) {
                Ok(date) => date + Duration::days(3),
                Err(..) => {
                    Warning::DateInputError.render(stdout);
                    return display_items_near_expiration(stdout, warehouse);
                }
            }
        },
        None => {
            Warning::UserCancel.render(stdout);
            return
        },
    };

    crossterm::execute!(stdout, MoveToNextLine(2)).unwrap();

    for (_, vec_item) in warehouse.get_sorted_list().iter() {

        let vec_item = vec_item.into_iter().filter(|item| {
            match item.get_expiration_date() {
                None => false,
                Some(date) => date < date_limit
            }
        });

        for item in vec_item {
                let (r, s, l, z) = item.get_coords_tuple().unwrap();
                let (id, name, quantity, quality, size, timestamp) = item.fields_to_string();
                let expiration_date = item.get_expiration_date().unwrap().format(&Iso8601::DATE).unwrap();
                crossterm::execute!(
                    stdout,
                    MoveToNextLine(1),
                    Print(format!("ID: {id}, Name: {name}, Quantity: {quantity}, Quality: {quality}, Size: {size}, Timestamp: {timestamp}")),
                    MoveToNextLine(1),
                    Print(format!("Row: {r}, Shelf: {s}, Level: {l}, Zone: {z}, Expiration Date: {expiration_date}")),
                ).unwrap();
        }
    }

    wait_for_keypress(vec![KeyCode::Esc]);
}

pub fn main_menu(stdout: &mut Stdout, warehouse: &mut Warehouse) {
    Menu::Main.render(stdout);

    loop {
        match read().unwrap() {
            Event::Key(key_event) if key_event.kind == KeyEventKind::Press => {
                match key_event.code {
                    KeyCode::Char('1') => {
                        allocate_new_item(stdout, warehouse, AllocationStrategy::First);
                        Menu::Main.render(stdout);
                    }
                    KeyCode::Char('2') => {
                        allocate_new_item(stdout, warehouse, AllocationStrategy::RR);
                        Menu::Main.render(stdout);
                    }
                    KeyCode::Char('3') => {
                        remove_item(stdout, warehouse);
                        Menu::Main.render(stdout);
                    },
                    KeyCode::Char('4') => {
                        search_item(stdout, warehouse, SearchType::ID);
                        Menu::Main.render(stdout);
                    },
                    KeyCode::Char('5') => {
                        search_item(stdout, warehouse, SearchType::Name);
                        Menu::Main.render(stdout);
                    },

                    KeyCode::Char('6') => {
                        display_sorted_items(stdout, warehouse);
                        Menu::Main.render(stdout);
                    },
                    KeyCode::Char('7') => {
                        display_items_near_expiration(stdout, warehouse);
                        Menu::Main.render(stdout);
                    },
                    KeyCode::Char('q') | KeyCode::Esc => return,
                    _ => {}
                }
            }
            _ => {}
        }
    }
}
