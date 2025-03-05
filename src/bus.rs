#![allow(non_upper_case_globals)]
use std::{fs::File, io::Read, path::Path};

use bitfield_struct::bitfield;
use log::{debug, error, trace, warn};

use crate::{cartridge::Cart, errors::InterruptSignal, pixel_ops::{PixelFIFO, PixelFetcher}, ppu::PPU};


#[derive(Debug)]
pub struct Bus {
    // entry point at 0x0100
    pub memory: [u8; 1 << 16],
    pub interrupt_handlers: InterruptHandlers,
    pub is_OAM_locked: bool, // locked to CPU
    pub is_VRAM_locked: bool, // idem
}

impl Bus {
    pub fn new(interrupt_handlers: InterruptHandlers) -> Self {
        return Bus { 
            memory: [0; 1 << 16],
            interrupt_handlers,
            is_OAM_locked: false,
            is_VRAM_locked: false,
        };
    }

    pub fn load_cartridge(&mut self, cart: Cart) {
        const _16kB: usize = 1<<14;
        let mut bank0 = [0u8; _16kB];
        let mut bank1 = [0u8; _16kB];
        bank0.clone_from_slice(&cart.bytes[0.._16kB]);
        bank1.clone_from_slice(&cart.bytes[_16kB..(_16kB + _16kB)]);
        self.memory[0.._16kB].clone_from_slice(&bank0);
        self.memory[_16kB..(_16kB + _16kB)].clone_from_slice(&bank1);
    }

    pub fn mem_read(&self, addr: u16) -> Result<u8, InterruptSignal> {
        // needed to compare with blargg dump
        /*let byte_read = if addr == 0xFF44 {
            0x90
        } else {
            self.memory[addr as usize]
        };*/
        if let Some(handler) = self.interrupt_handlers.read_addr_interrupt {
            if handler(addr) {
                return Err(InterruptSignal::ReadFromAddress(addr));
            }
        }

        let byte_read = 
            if self.is_OAM_locked && addr >= OAM_start_a  && addr <= OAM_end_a {
                // reading OAM while it is locked, return garbage
                // see https://gbdev.io/pandocs/Rendering.html
                trace!("Reading OAM while locked!");
                0xFF
            }
            else if self.is_VRAM_locked && addr >= VRAM_start_a  && addr <= VRAM_end_a {
                // reading VRAM while it is locked, return garbage
                trace!("Reading VRAM while locked!");
                0xFF
            }
            else {
                self.memory[addr as usize]
            };
        debug!("Reading bus at {:#06X}: {:#04X}", addr, byte_read);
        if let Some(handler) = self.interrupt_handlers.read_content_interrupt {
            if handler(byte_read) {
                return Err(InterruptSignal::ReadFromAddress(addr));
            }
        }
        return Ok(byte_read);
    }

    pub fn mem_write(&mut self, addr: u16, val: u8) -> Result<(), InterruptSignal> {
        if let Some(handler) = self.interrupt_handlers.write_addr_interrupt {
            if handler(addr) {
                return Err(InterruptSignal::WriteToAddress(addr));
            }
        }
        debug!("Writing to bus at {:#06X}: {:#04X}", addr, val);
        if addr > 0x7FFF {
            // exclude read-only addresses
            if addr == LY_a { // LY
                warn!("Trying to write to LY at {:#06X}", addr);
                Ok(())
            }
            else if addr == STAT_a {
                // some of the bits or read-only
                let stat = self.memory[addr as usize];
                let mask = 0b1111_1000;
                let new_stat = (stat & !mask) | (val & mask);
                self.memory[addr as usize] = new_stat;
                if let Some(handler) = self.interrupt_handlers.write_content_interrupt {
                    if handler(new_stat) {
                        return Err(InterruptSignal::WriteToAddress(addr));
                    }
                }
                Ok(())
            }
            else if addr == DIV_a {
                // writing anything resets register to 0
                self.memory[addr as usize] = 0;
                Ok(())
            }
            else { // valid writable address
                if self.is_OAM_locked && addr >= OAM_start_a  && addr <= OAM_end_a {
                    // writing to OAM while it is locked, do nothing
                    // see https://gbdev.io/pandocs/Rendering.html
                    trace!("Writing to OAM while locked!");
                    Ok(())
                } 
                else if self.is_VRAM_locked && addr >= VRAM_start_a  && addr <= VRAM_end_a {
                    // writing to VRAM while it is locked, do nothing
                    trace!("Writing to VRAM while locked!");
                    Ok(())
                }
                else {
                    self.memory[addr as usize] = val;
                    if let Some(handler) = self.interrupt_handlers.write_content_interrupt {
                        if handler(val) {
                            return Err(InterruptSignal::WriteToAddress(addr));
                        }
                    }
                    Ok(())
                }
            }
        }
        else {
            // else trying to write to ROM
            warn!("Trying to write to ROM at {:#06X}", addr);
            Ok(())
        }
        
    }

    // when PPU needs to access its own memory on the bus that would otherwise be blocked for CPU
    pub fn direct_ppu_read(&self, ppu: &PPU, addr: u16) -> u8 {
        let byte_read = self.memory[addr as usize];
        return byte_read;
    }

    pub fn direct_ppu_write(&mut self, ppu: &PPU, addr: u16, val: u8) {
        self.memory[addr as usize] = val;
    }

    pub fn direct_fifo_read(&self, fifo: &PixelFIFO, addr: u16) -> u8 {
        let byte_read = self.memory[addr as usize];
        return byte_read;
    }

    pub fn direct_fifo_write(&mut self, fifo: &PixelFIFO, addr: u16, val: u8) {
        self.memory[addr as usize] = val;
    }

    pub fn direct_pixfetcher_read(&self, pixfetcher: &PixelFetcher, addr: u16) -> u8 {
        let byte_read = self.memory[addr as usize];
        return byte_read;
    }

    pub fn direct_pixfetcher_write(&mut self, pixfetcher: &PixelFetcher, addr: u16, val: u8) {
        self.memory[addr as usize] = val;
    }

 
    pub fn overwrite_from_file(&mut self, start_byte: usize, path: impl AsRef<Path>) {
        let mut file = File::open(&path).unwrap();
        let mut bytes:Vec<u8> = vec![];
        let byte_count = file.read_to_end(&mut bytes).unwrap();
        trace!("Read {} bytes from {}", byte_count, path.as_ref().to_str().unwrap());
        println!("{:?}", bytes);
        self.memory[start_byte..start_byte + byte_count].copy_from_slice(bytes.as_slice());
    }
}


#[derive(Debug, Default)]
pub struct InterruptHandlers {
    pub read_addr_interrupt: Option<fn(u16) -> bool>,
    pub read_content_interrupt: Option<fn(u8) -> bool>,
    pub write_addr_interrupt: Option<fn(u16) -> bool>,
    pub write_content_interrupt: Option<fn(u8) -> bool>,
}
impl InterruptHandlers {
    pub fn new() -> Self {
        return InterruptHandlers::default();
    }

    pub fn with_read_addr_interrupt(mut self, handler: fn(u16) -> bool) -> Self {
        self.read_addr_interrupt = Some(handler);
        return self;
    }

    pub fn with_read_content_interrupt(mut self, handler: fn(u8) -> bool) -> Self {
        self.read_content_interrupt = Some(handler);
        return self;
    }

    pub fn with_write_addr_interrupt(mut self, handler: fn(u16) -> bool) -> Self {
        self.write_addr_interrupt = Some(handler);
        return self;
    }

    pub fn with_write_content_interrupt(mut self, handler: fn(u8) -> bool) -> Self {
        self.write_content_interrupt = Some(handler);
        return self;
    }
}

#[bitfield(u8)]
pub struct LCDCReg { // 0xFF40
    pub bgwin_enable: bool,
    pub obj_enable: bool,
    pub obj_size: bool,
    pub bg_tile_map: bool,
    pub bgwin_tile_area: bool,
    pub win_enable: bool,
    pub win_tile_map: bool,
    pub lcdppu_enable: bool,
}

#[bitfield(u8)]
pub struct STATReg { // 0xFF41
    #[bits(2)]
    pub mode: u8,
    pub lyc_eq_ly: bool,
    pub mode0_int_select: bool,
    pub mode1_int_select: bool,
    pub mode2_int_select: bool,
    pub lyc_int_select: bool,
    pub unused: bool,
}

#[derive(Debug, Clone)]
pub enum GBInterrupt {
    // with associated handler address
    Vblank  = 0x0040,
    Stat    = 0x0048,
    Timer   = 0x0050,
    Serial  = 0x0058,
    Joypad  = 0x0060
}


pub const VRAM_start_a  : u16 = 0x8000;
pub const VRAM_end_a    : u16 = 0x9FFF;
pub const OAM_start_a   : u16 = 0xFE00;
pub const OAM_end_a     : u16 = 0xFE9F;

pub const DIV_a         : u16 = 0xFF04;
pub const TIMA_a        : u16 = 0xFF05;
pub const TMA_a         : u16 = 0xFF06;
pub const TAC_a         : u16 = 0xFF07;

pub const IF_a          : u16 = 0xFF0F; // set by PPU or other sources
pub const LCDC_a        : u16 = 0xFF40;
pub const STAT_a        : u16 = 0xFF41;
pub const SCY_a         : u16 = 0xFF42;
pub const SCX_a         : u16 = 0xFF43;
pub const LY_a          : u16 = 0xFF44;
pub const LYC_a         : u16 = 0xFF45;
pub const DMA_a         : u16 = 0xFF46;
pub const IE_a          : u16 = 0xFFFF; // set by CPU when wanting to trigger
