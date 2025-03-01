use std::{cell::RefCell, rc::Rc};

use log::{error, trace, warn};

use crate::{bus::{self, Bus, LCDCReg, STATReg}, errors::InterruptSignal};

#[derive(Debug)]
pub enum Mode {
    Mode2_OAM,
    Mode3_Pixel,
    Mode0_Hblank,
    Mode1_Vblank,
}
impl From<u8> for Mode {
    fn from(value: u8) -> Self {
        match value {
            0 => Mode::Mode0_Hblank,
            1 => Mode::Mode1_Vblank,
            2 => Mode::Mode2_OAM,
            3 => Mode::Mode3_Pixel,
            x => panic!("Value too big ({}), doesn't match a mode", x)
        }
    }
}
impl Into<u8> for Mode {
    fn into(self) -> u8 {
        match self {
            Mode::Mode2_OAM => 2,
            Mode::Mode3_Pixel => 3,
            Mode::Mode0_Hblank => 0,
            Mode::Mode1_Vblank => 1,
        }
    }
}

#[derive(Debug)]
pub struct PPU<'a> {
    pub bus: &'a Rc<RefCell<Bus>>,
    pub line_tick: u64,
}

impl<'a> PPU<'a> {
    pub fn new(bus: &'a Rc<RefCell<Bus>>) -> Self {
        let mut ppu = PPU { bus, line_tick: 0 };

        // BOOT
        // see https://gbdev.io/pandocs/Power_Up_Sequence.html#cpu-registers
        trace!("Start PPU BOOT");
        ppu.set_LCDC(LCDCReg::from_bits(0x91));
        ppu.set_STAT(STATReg::from_bits(0x85));
        ppu.set_LY(144); // TODO different from normal startup value (0), but consistent with default vblank

        trace!("End PPU BOOT");
        return ppu;
    }

    pub fn set_LY(&mut self, val: u8) {
        self.bus.borrow_mut().direct_ppu_write(self, bus::LY_a, val);
    }

    pub fn get_LY(&self) -> u8 {
        return self.bus.borrow().direct_ppu_read(self, bus::LY_a);
    }

    pub fn get_LCDC(&self) -> LCDCReg {
        return self.bus.borrow().direct_ppu_read(self, bus::LCDC_a).into();
    }

    pub fn set_LCDC(&mut self, val: LCDCReg) {
        self.bus.borrow_mut().direct_ppu_write(self, bus::LCDC_a, val.into_bits());
    }

    pub fn get_STAT(&self) -> STATReg {
        return self.bus.borrow().direct_ppu_read(self, bus::STAT_a).into();
    }

    pub fn set_STAT(&mut self, val: STATReg) {
        self.bus.borrow_mut().direct_ppu_write(self, bus::STAT_a, val.into_bits());
    }

    pub fn update_lyc_eq_ly(&mut self) {
        trace!("Update lyc==ly STAT flag");
        let lyc = self.bus.borrow().direct_ppu_read(self, bus::LYC_a);
        let mut stat_reg = self.get_STAT();
        stat_reg.set_lyc_eq_ly(lyc == self.get_LY());
        self.set_STAT(stat_reg);
    }

    // atomic ppu work cycle = 2 T-cycle
    pub fn do_work(&mut self) -> Result<(), InterruptSignal> {
        trace!("----- PPU -----");
        
        // get all of the PPU state from the actual registers from bus
        // (registers that are normally internal to the PPU)
        let ly = self.get_LY();
        let current_mode = Mode::from(self.get_STAT().mode());

        trace!("ly: {} x: {} mode: {:?}", ly, self.line_tick, current_mode);
        trace!("LCDC: {:?}", self.get_LCDC());
        trace!("STAT: {:?}", self.get_STAT());

        match current_mode {
            Mode::Mode2_OAM => {

            },
            Mode::Mode3_Pixel => {

            },
            Mode::Mode0_Hblank =>{

            },
            Mode::Mode1_Vblank =>{

                // state transition
                self.line_tick += 2;
                if self.line_tick >= 456 {
                    // end of line
                    self.line_tick -= 456;
                    if self.line_tick != 0 {
                        error!("Potential bug here");
                    }
                    if ly == 153 {
                        self.set_LY(0);
                        let mut stat_reg = self.get_STAT();
                        stat_reg.set_mode(Mode::Mode2_OAM.into());
                        self.set_STAT(stat_reg);
                    }
                    else {
                        self.set_LY(ly + 1);
                    }
                }
            },
        }

        self.update_lyc_eq_ly();
        
        
        Ok(())
    }
}