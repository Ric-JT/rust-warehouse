mod ui;
mod warehouse;

use std::io::{Stdout, stdout};

use ui::main_menu;
use warehouse::Warehouse;

use crossterm::{
    self,
    terminal::{self, EnterAlternateScreen, LeaveAlternateScreen},
};

fn terminal_cleanup(stdout: &mut Stdout) {
    crossterm::execute!(
        stdout,
        crossterm::cursor::Show,
        LeaveAlternateScreen,
    ).unwrap();

    terminal::disable_raw_mode().unwrap();
}

fn main() {
    let mut warehouse = Warehouse::new();

    let mut stdout = stdout();

    terminal::enable_raw_mode().unwrap();

    crossterm::execute!(stdout, EnterAlternateScreen).unwrap();

    main_menu(&mut stdout, &mut warehouse);

    terminal_cleanup(&mut stdout);
}
