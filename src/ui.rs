use std::fmt;
use std::io::Stdout;

use crate::warehouse::{
    self, AllocationStrategy, Item, Quality, SearchType, Warehouse, WarehouseCoords,
};

use crossterm::{
    cursor::{DisableBlinking, EnableBlinking, Hide, MoveTo, MoveToNextLine, Show},
    event::{Event, KeyCode, KeyEventKind, read},
    style::Print,
    terminal::{Clear, ClearType},
};
use time::{Date, Duration, format_description::well_known::Iso8601};

use UiError::*;
enum UiError {
    UserCancel,
    DateInputError,
    WarehouseError(warehouse::WarehouseError),
}

impl fmt::Display for UiError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::UserCancel => write!(f, "Operation cancelled by user"),
            Self::DateInputError => write!(f, "Error in date input"),
            Self::WarehouseError(e) => e.fmt(f),
        }
    }
}

impl From<warehouse::WarehouseError> for UiError {
    fn from(value: warehouse::WarehouseError) -> Self {
        Self::WarehouseError(value)
    }
}

fn render_message(message: String, stdout: &mut Stdout) {
    crossterm::execute!(
        stdout,
        Clear(ClearType::All),
        MoveTo(0, 0),
        Print(message),
        MoveToNextLine(1),
        Print("Press esc or enter to continue"),
    ).unwrap();

    wait_for_keypress(vec![KeyCode::Esc, KeyCode::Enter]);
}

enum InputType {
    Name,
    Number,
    Date,
}

impl InputType {
    fn accepts(&self, c: char) -> bool {
        match &self {
            Self::Name => c.is_ascii_alphanumeric() || c == ' ',
            Self::Number => c.is_ascii_digit(),
            Self::Date => c.is_ascii_digit() || c == '-',
        }
    }
}

fn input_with_echo(
    stdout: &mut Stdout,
    column: u16,
    row: u16,
    input_type: &InputType,
) -> Result<String, UiError> {
    let mut input = String::new();

    crossterm::execute!(
        stdout,
        MoveTo(column, row),
        Show,
        EnableBlinking,
    ).unwrap();

    let result = loop {
        match read().unwrap() {
            Event::Key(key_event) if key_event.kind == KeyEventKind::Press => {
                match key_event.code {
                    KeyCode::Char(c) if input_type.accepts(c) => input.push(c),
                    KeyCode::Backspace => { input.pop(); }
                    KeyCode::Enter => {
                        if input.is_empty() {
                            break Err(UserCancel);
                        } else {
                            break Ok(input);
                        }
                    }
                    KeyCode::Esc => break Err(UserCancel),
                    _ => {}
                }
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
    )
    .unwrap();

    result
}

fn wait_for_keypress(valid_keys: Vec<KeyCode>) {
    loop {
        match read().unwrap() {
            Event::Key(key_event) if key_event.kind == KeyEventKind::Press => {
                if valid_keys.contains(&key_event.code) {
                    return;
                }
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
                    MoveTo(0, 0),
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
                    MoveTo(0, 0),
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
                    MoveTo(0, 0),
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
                    MoveTo(0, 0),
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

fn new_item_menu(stdout: &mut Stdout) -> Result<Item, UiError> {
    Menu::NewItem.render(stdout);

    let id = input_with_echo(stdout, 4, 3, &InputType::Number)?
        .parse().unwrap();
    let name = input_with_echo(stdout, 6, 4, &InputType::Name)?;
    let quantity = input_with_echo(stdout, 10, 5, &InputType::Number)?
        .parse().unwrap();

    crossterm::execute!(
        stdout,
        MoveTo(9, 6),
        Print("(N)ormal, (O)versized or (F)ragile"),
    ).unwrap();

    let quality = loop {
        match read().unwrap() {
            Event::Key(key_event) if key_event.kind == KeyEventKind::Press => {
                match key_event.code {
                    KeyCode::Char('n') => break Quality::Normal,
                    KeyCode::Char('o') => {
                        crossterm::execute!(
                            stdout,
                            MoveTo(0, 7),
                            Print("Size of Oversized Item: "),
                        ).unwrap();

                        let item_size = input_with_echo(stdout, 24, 7, &InputType::Number)?
                            .parse().unwrap();

                        break Quality::Oversized(item_size);
                    }
                    KeyCode::Char('f') => {
                        crossterm::execute!(
                            stdout,
                            MoveTo(0, 7),
                            Print("Max Level of Fragile Item: "),
                            MoveToNextLine(1),
                            Print("Expiration Date (YYYY-MM-DD): ")
                        ).unwrap();

                        let max_level = input_with_echo(stdout, 27, 7, &InputType::Number)?
                            .parse().unwrap();
                        let input = input_with_echo(stdout, 30, 8, &InputType::Date)?;

                        let date = match Date::parse(&input, &Iso8601::DATE) {
                            Ok(date) => date + Duration::days(3),
                            Err(..) => {
                                render_message(DateInputError.to_string(), stdout);
                                return new_item_menu(stdout);
                            }
                        };

                        break Quality::Fragile { max_level, date };
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    };

    Ok(Item::new(id, name, quantity, quality))
}

fn allocate_new_item(
    stdout: &mut Stdout,
    warehouse: &mut Warehouse,
    strategy: AllocationStrategy,
) -> Result<(), UiError> {
    let mut new_item = new_item_menu(stdout)?;

    let coords = warehouse.find_valid_spot(&new_item, strategy)?;
    new_item.set_coords(coords);

    warehouse.add_item(new_item)?;
    Ok(())
}

fn search_item(
    stdout: &mut Stdout,
    warehouse: &Warehouse,
    search_type: SearchType,
) -> Result<(), UiError> {
    Menu::SearchItem.render(stdout);

    let query = match search_type {
        SearchType::ID => {
            crossterm::execute!(
                stdout,
                MoveTo(15, 0),
                Print("ID"),
                MoveTo(0, 3),
                Print("  ID"),
                MoveTo(6, 3),
            ).unwrap();
            input_with_echo(stdout, 6, 3, &InputType::Number)
        }
        SearchType::Name => {
            crossterm::execute!(
                stdout,
                MoveTo(15, 0),
                Print("Name"),
                MoveTo(0, 3),
                Print("Name"),
                MoveTo(6, 3),
            ).unwrap();
            input_with_echo(stdout, 6, 3, &InputType::Name)
        }
    }?;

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
        }
        Some(results) => {
            for result in results {
                let (r, s, l, z) = result.get_coords_tuple().unwrap();
                let (id, name, quantity, quality, size, timestamp) = result.fields_to_string();
                crossterm::execute!(
                    stdout,
                    MoveToNextLine(1),
                    Print(format!("ID: {id}, Name: {name}, Quantity: {quantity}, Quality: {quality}, Size: {size}, Timestamp: {timestamp}")),
                    MoveToNextLine(1),
                    Print(format!("Row: {r}, Shelf: {s}, Level: {l}, Zone: {z}")),
                ).unwrap();
            }
        }
    }

    wait_for_keypress(vec![KeyCode::Esc]);
    Ok(())
}

fn remove_item(stdout: &mut Stdout, warehouse: &mut Warehouse) -> Result<(), UiError> {
    Menu::RemoveItem.render(stdout);

    let input = input_with_echo(stdout, 17, 3, &InputType::Number)?
        .parse().unwrap();
    let coords = WarehouseCoords::from_flattened(input);

    warehouse.remove_item(coords)?;
    Ok(())
}

fn display_sorted_items(stdout: &mut Stdout, warehouse: &Warehouse) -> Result<(), UiError> {
    crossterm::execute!(
        stdout,
        Clear(ClearType::All),
        MoveTo(0, 0),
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
    Ok(())
}

fn display_items_near_expiration(
    stdout: &mut Stdout,
    warehouse: &Warehouse,
) -> Result<(), UiError> {
    crossterm::execute!(
        stdout,
        Clear(ClearType::All),
        MoveTo(0, 0),
        Print("Date to check for items close to expiration (<3 days): "), //cursor at (55,0)
        MoveToNextLine(1),
        Print("Press esc when finished"),
    ).unwrap();

    let input = input_with_echo(stdout, 55, 0, &InputType::Date)?;
    let date_limit = match Date::parse(&input, &Iso8601::DATE) {
        Ok(date) => date + Duration::days(3),
        Err(..) => return Err(DateInputError),
    };

    crossterm::execute!(stdout, MoveToNextLine(2)).unwrap();

    for (_, vec_item) in warehouse.get_sorted_list().iter() {
        let vec_item = vec_item.iter()
            .filter(|item| match item.get_expiration_date() {
                None => false,
                Some(date) => date < date_limit,
        });

        for item in vec_item {
            let (r, s, l, z) = item.get_coords_tuple().unwrap();
            let (id, name, quantity, quality, size, timestamp) = item.fields_to_string();
            let expiration_date = item
                .get_expiration_date().unwrap()
                .format(&Iso8601::DATE).unwrap();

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
    Ok(())
}

pub fn main_menu(stdout: &mut Stdout, warehouse: &mut Warehouse) {
    Menu::Main.render(stdout);

    loop {
        let result = match read().unwrap() {
            Event::Key(key_event) if key_event.kind == KeyEventKind::Press => {
                match key_event.code {
                    KeyCode::Char('1') => allocate_new_item(stdout, warehouse, AllocationStrategy::First),
                    KeyCode::Char('2') => allocate_new_item(stdout, warehouse, AllocationStrategy::RR),
                    KeyCode::Char('3') => remove_item(stdout, warehouse),
                    KeyCode::Char('4') => search_item(stdout, warehouse, SearchType::ID),
                    KeyCode::Char('5') => search_item(stdout, warehouse, SearchType::Name),
                    KeyCode::Char('6') => display_sorted_items(stdout, warehouse),
                    KeyCode::Char('7') => display_items_near_expiration(stdout, warehouse),
                    KeyCode::Char('q') | KeyCode::Esc => return,
                    _ => Ok(()),
                }
            }
            _ => Ok(()),
        };
        if let Err(e) = result {
            render_message(e.to_string(), stdout)
        }
        Menu::Main.render(stdout);
    }
}
