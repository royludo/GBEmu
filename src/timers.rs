use std::{cell::RefCell, rc::Rc};

use log::trace;

use crate::{bus::{self, Bus}, errors::InterruptSignal};




#[derive(Debug)]
pub struct Timers<'a> {
    pub bus: &'a Rc<RefCell<Bus>>,
    pub div_tick: u64, // TODO maybe missing stop interaction
    pub tima_tick: u64,
}
impl<'a> Timers<'a> {
    pub fn new(bus: &'a Rc<RefCell<Bus>>) -> Self {
        let timers = Timers { 
            bus,
            div_tick: 0,
            tima_tick: 0,
        };

        // BOOT
        // see https://gbdev.io/pandocs/Power_Up_Sequence.html#cpu-registers
        trace!("Start timers BOOT");
        timers.bus.borrow_mut().mem_write(bus::DIV_a, 0xAB).unwrap();
        timers.bus.borrow_mut().mem_write(bus::TIMA_a, 0x00).unwrap();
        timers.bus.borrow_mut().mem_write(bus::TMA_a, 0x00).unwrap();
        timers.bus.borrow_mut().mem_write(bus::TAC_a, 0xF8).unwrap();
        trace!("End timers BOOT");
        return timers;
    }

    pub fn do_work(&mut self) -> Result<(), InterruptSignal> {

        if self.div_tick == 256 {
            // DIV reg should be incremented
            self.div_tick = 0;
            let div = self.bus.borrow().memory[bus::DIV_a as usize];
            let new_div = div.wrapping_add(1);
            self.bus.borrow_mut().memory[bus::DIV_a as usize] = new_div;
        }
        self.div_tick += 1;

        let tac = self.bus.borrow().memory[bus::TAC_a as usize];
        let tima_enabled = (tac & 0b0000_0100) > 0;

        if tima_enabled {
            let tima_clock_bits = tac & 0b0000_0011;
            let increment_tima_at_tick = match tima_clock_bits {
                0 => {
                    256*4
                },
                1 => {
                    4*4
                },
                2 => {
                    16*4
                },
                3 => {
                    64*4 // same as DIV
                },
                _ => panic!("Unexpected TAC value for TIMA clock, value too high")
            };

            if self.tima_tick == increment_tima_at_tick {
                // TIMA reg should be incremented
                self.tima_tick = 0;
                let tima = self.bus.borrow().memory[bus::TIMA_a as usize];
                let (new_tima, has_overflowed) = tima.overflowing_add(1);
                if has_overflowed {
                    let tma = self.bus.borrow().memory[bus::TMA_a as usize];
                    self.bus.borrow_mut().memory[bus::TIMA_a as usize] = tma;
                    // fire interrupt
                    // set LCD bit from IF
                    let mut IF_reg = self.bus.borrow().memory[bus::IF_a as usize];
                    IF_reg = IF_reg | 0b0000_0100;
                    self.bus.borrow_mut().memory[bus::IF_a as usize] = IF_reg;

                }
                else {
                    self.bus.borrow_mut().memory[bus::TIMA_a as usize] = new_tima;
                }
                
            }

            self.tima_tick += 1;
        }
        Ok(())
    }
}