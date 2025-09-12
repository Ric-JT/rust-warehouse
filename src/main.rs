mod warehouse;
mod ui;

use std::io::{stdout};

use warehouse::Warehouse;
use ui::main_menu;

use crossterm::terminal;

fn main() {
    let mut warehouse = Warehouse::new();

    let mut stdout = stdout();

    terminal::enable_raw_mode().unwrap();

    main_menu(&mut stdout, &mut warehouse);

    terminal::disable_raw_mode().unwrap();
}
