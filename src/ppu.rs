use std::{cell::RefCell, collections::VecDeque, rc::Rc};

use bitfield_struct::bitfield;
use log::{error, trace, warn};

use crate::{bus::{self, Bus, IF_a, LCDCReg, STATReg}, errors::InterruptSignal, pixel_ops::{PixelFIFO, PixelFetcher}};


#[derive(Debug)]
pub struct PPU<'a> {
    pub bus: &'a Rc<RefCell<Bus>>,
    pub line_tick: u64,
    pub screen: [u8; 256*256],
    pub visible_sprites: Vec<OAMEntry>, // TODO when to empty it ?! vblank hblank ? start of oam ?
    pub object_fifo: PixelFIFO<'a>,
    pub background_fifo: PixelFIFO<'a>,
    pub pixel_fetcher: PixelFetcher<'a>,
    pub stat_interrupt_line: bool,
}

impl<'a> PPU<'a> {
    pub fn new(bus: &'a Rc<RefCell<Bus>>) -> Self {
        let mut ppu = PPU { 
            bus, 
            line_tick: 0,
            screen: [0; 256*256],
            visible_sprites: vec![],
            object_fifo: PixelFIFO::new(bus),
            background_fifo: PixelFIFO::new(bus),
            pixel_fetcher: PixelFetcher::new(bus),
            stat_interrupt_line: false,
         };

        // BOOT
        // see https://gbdev.io/pandocs/Power_Up_Sequence.html#cpu-registers
        trace!("Start PPU BOOT");
        ppu.set_LCDC(LCDCReg::from_bits(0x91));
        ppu.set_STAT(STATReg::from_bits(0x85));
        //ppu.set_LY(144); // TODO different from normal startup value (0), but consistent with default vblank
        ppu.set_LY(153); // for easier debug
        //ppu.set_LY(0);

        ppu.bus.borrow_mut().direct_ppu_write(&ppu, bus::IF_a, 0xE1);
        ppu.bus.borrow_mut().direct_ppu_write(&ppu, bus::IE_a, 0x00);

        trace!("End PPU BOOT");
        return ppu;
    }

    fn set_LY(&mut self, val: u8) {
        self.bus.borrow_mut().direct_ppu_write(self, bus::LY_a, val);
    }

    fn get_LY(&self) -> u8 {
        return self.bus.borrow().direct_ppu_read(self, bus::LY_a);
    }

    fn get_LCDC(&self) -> LCDCReg {
        return self.bus.borrow().direct_ppu_read(self, bus::LCDC_a).into();
    }

    fn set_LCDC(&mut self, val: LCDCReg) {
        self.bus.borrow_mut().direct_ppu_write(self, bus::LCDC_a, val.into_bits());
    }

    fn get_STAT(&self) -> STATReg {
        return self.bus.borrow().direct_ppu_read(self, bus::STAT_a).into();
    }

    fn set_STAT(&mut self, val: STATReg) {
        self.bus.borrow_mut().direct_ppu_write(self, bus::STAT_a, val.into_bits());
    }

    fn update_lyc_eq_ly(&mut self) {
        trace!("Update lyc==ly STAT flag");
        let lyc = self.bus.borrow().direct_ppu_read(self, bus::LYC_a);
        let mut stat_reg = self.get_STAT();
        stat_reg.set_lyc_eq_ly(lyc == self.get_LY());
        self.set_STAT(stat_reg);
    }

    fn transition_to_mode2(&mut self) {
        let mut stat_reg = self.get_STAT();
        stat_reg.set_mode(Mode::Mode2_OAM.into());
        self.set_STAT(stat_reg);

        // lock OAM region
        self.bus.borrow_mut().is_OAM_locked = true;

        self.visible_sprites.clear();
    }

    fn transition_to_mode3(&mut self) {
        let mut stat_reg = self.get_STAT();
        stat_reg.set_mode(Mode::Mode3_Pixel.into());
        self.set_STAT(stat_reg);

        // lock VRAM region
        self.bus.borrow_mut().is_VRAM_locked = true;

        // clear FIFO
        self.object_fifo.fifo.clear();
        self.background_fifo.fifo.clear();

        // start FIFO
        self.pixel_fetcher.start_line(
            self.get_LY(),
            self.bus.borrow().direct_ppu_read(&self, bus::SCX_a),
            self.bus.borrow().direct_ppu_read(&self, bus::SCY_a),
        );

    }

    fn transition_to_mode0(&mut self) {
        let mut stat_reg = self.get_STAT();
        stat_reg.set_mode(Mode::Mode0_Hblank.into());
        self.set_STAT(stat_reg);

        // unlock OAM and VRAM
        self.bus.borrow_mut().is_OAM_locked = false;
        self.bus.borrow_mut().is_VRAM_locked = false;

    }

    fn transition_to_mode1(&mut self) {
        let mut stat_reg = self.get_STAT();
        stat_reg.set_mode(Mode::Mode1_Vblank.into());
        self.set_STAT(stat_reg);

        let mut IF_reg = self.bus.borrow().direct_ppu_read(&self, bus::IF_a);
        IF_reg = IF_reg | 0b0000_0001;
        self.bus.borrow_mut().direct_ppu_write(&self, bus::IF_a, IF_reg);
    }

    /*
        see also https://www.reddit.com/r/EmuDev/comments/aihkvs
        compare the STAT condition bits to the state of the stat line
        if stat line transition from false to true, fire interrupt
     */
    fn fire_stat_interrupt(&mut self) -> bool {

        let stat = self.get_STAT();
        //let mut or_result = stat.mode0_int_select() || stat.mode1_int_select() || stat.mode2_int_select(); // TODO wrong, check if in mode
        let mut or_result = false;
        if stat.mode0_int_select() {
            or_result |= stat.mode() == 0;
        }
        if stat.mode1_int_select() {
            or_result |= stat.mode() == 1;
        }
        if stat.mode2_int_select() {
            or_result |= stat.mode() == 2;
        }
        if stat.lyc_int_select() {
            or_result |= stat.lyc_eq_ly();
        }

        if self.stat_interrupt_line == false && or_result {
            self.stat_interrupt_line = true;
            return true;
        }
        else {
            self.stat_interrupt_line = or_result;
            return false;
        }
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
                trace!("OAM search");
                // read entire OAM entry (4 bytes), use 2 cycles which is this call's tick credit
                let oam_addr = bus::OAM_start_a + (self.line_tick as u16 * 2);
                trace!("Read 4 byte entry at addr: {:#06X}", oam_addr);
                let byte0 = self.bus.borrow().direct_ppu_read(self, oam_addr);
                let byte1 = self.bus.borrow().direct_ppu_read(self, oam_addr + 1);
                let byte2 = self.bus.borrow().direct_ppu_read(self, oam_addr + 2);
                let byte3 = self.bus.borrow().direct_ppu_read(self, oam_addr + 3);

                let oam_entry = OAMEntry{
                    y_pos: byte0,
                    x_pos: byte1,
                    tile_index: byte2,
                    flags: OAMByte3Flags::from_bits(byte3),
                };
                trace!("OAM entry: {:?}", oam_entry);

                let obj_height: u8 = if self.get_LCDC().obj_size() {16} else {8};
                let current_screen_y = ly + 16;
                if current_screen_y >= oam_entry.y_pos && current_screen_y < oam_entry.y_pos + obj_height {
                    // object/sprite is visible
                    trace!("sprite is visible");
                    self.visible_sprites.push(oam_entry);
                }
                
                // state transition
                self.line_tick += 2;
                if self.line_tick >= 80 {
                    trace!("Found {} total visible sprites", self.visible_sprites.len());
                    self.transition_to_mode3();
                }

            },
            Mode::Mode3_Pixel => {

                self.pixel_fetcher.do_work();

                // for now, push a random color to the screen and when we get to x = 160 hblank
                let mut screen_x = self.line_tick as i32 - 12 - 80;
                warn!("screen_x: {}", screen_x);
                if screen_x >= 160 {
                    // transition
                    self.transition_to_mode0();
                }
                else if screen_x >= 0 {
                    let screen_array_index = ly as usize * 256 + screen_x as usize;
                    self.screen[screen_array_index] = (((screen_x as u32 + ly as u32) % 4) * 70) as u8;
                    screen_x += 1;
                    let screen_array_index = ly as usize * 256 + screen_x as usize;
                    self.screen[screen_array_index] = (((screen_x as u32 + ly as u32) % 4) * 70) as u8;
                    warn!("screen_array_index: {}", screen_array_index);
                    warn!("screen: {:?}", &self.screen[0..16]);
                }
                // if screen x negative (at start) do nothing

                self.line_tick += 2;


            },
            Mode::Mode0_Hblank =>{

                self.line_tick += 2;
                if self.line_tick >= 456 {
                    // end of line
                    self.line_tick -= 456;
                    if self.line_tick != 0 {
                        error!("Potential bug here");
                    }
                    if ly == 143 {
                        self.transition_to_mode1();
                    }
                    else {
                        self.transition_to_mode2();
                    }
                    self.set_LY(ly + 1);
                }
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
                        self.transition_to_mode2();
                    }
                    else {
                        self.set_LY(ly + 1);
                    }
                }
            },
        }

        self.update_lyc_eq_ly();
        if self.fire_stat_interrupt() {
            // set LCD bit from IF
            let mut IF_reg = self.bus.borrow().direct_ppu_read(&self, bus::IF_a);
            IF_reg = IF_reg | 0b0000_0010;
            self.bus.borrow_mut().direct_ppu_write(&self, bus::IF_a, IF_reg);
        }
        
        
        Ok(())
    }
}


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

#[bitfield(u8)]
pub struct OAMByte3Flags { 
    #[bits(4)]
    pub unused: u8, // CGB mode only stuff
    pub dmg_palette: bool,
    pub xflip: bool,
    pub yflip: bool,
    pub priority: bool,
}

#[derive(Debug)]
pub struct OAMEntry {
    pub y_pos: u8,
    pub x_pos: u8,
    pub tile_index: u8,
    pub flags: OAMByte3Flags,
}
