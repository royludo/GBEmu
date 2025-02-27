use std::{cell::RefCell, rc::Rc};

use crate::{bus::Bus, errors::InterruptSignal};


#[derive(Debug)]
pub struct PPU<'a> {
    pub bus: &'a Rc<RefCell<Bus>>,
}

impl<'a> PPU<'a> {
    pub fn new(bus: &'a Rc<RefCell<Bus>>) -> Self {
        return PPU { bus };
    }

    pub fn do_work(&mut self) -> Result<(), InterruptSignal> {
        self.bus.borrow().mem_read( 0x0000);
        self.bus.borrow().direct_ppu_read(self, 0);

        Ok(())
    }
}