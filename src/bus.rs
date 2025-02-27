use std::{fs::File, io::Read, path::Path};

use log::{debug, error, trace, warn};

use crate::{cartridge::Cart, errors::InterruptSignal, ppu::PPU};


#[derive(Debug)]
pub struct Bus {
    // entry point at 0x0100
    pub memory: [u8; 1 << 16],
    pub interrupt_handlers: InterruptHandlers,
}

impl Bus {
    pub fn new(interrupt_handlers: InterruptHandlers) -> Self {
        return Bus { 
            memory: [0; 1 << 16],
            interrupt_handlers,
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
        let byte_read = self.memory[addr as usize];
        debug!("Reading bus at {:#06X}: {:#04X}", addr, byte_read);
        if let Some(handler) = self.interrupt_handlers.read_addr_interrupt {
            if handler(addr) {
                return Err(InterruptSignal::ReadFromAddress(addr));
            }
        }
        if let Some(handler) = self.interrupt_handlers.read_content_interrupt {
            if handler(byte_read) {
                return Err(InterruptSignal::ReadFromAddress(addr));
            }
        }
        return Ok(byte_read);
    }

    pub fn mem_write(&mut self, addr: u16, val: u8) -> Result<(), InterruptSignal> {
        debug!("Writing to bus at {:#06X}: {:#04X}", addr, val);
        if addr > 0x7FFF {
            self.memory[addr as usize] = val;
            if let Some(handler) = self.interrupt_handlers.write_addr_interrupt {
                if handler(addr) {
                    return Err(InterruptSignal::WriteToAddress(addr));
                }
            }
            if let Some(handler) = self.interrupt_handlers.write_content_interrupt {
                if handler(val) {
                    return Err(InterruptSignal::WriteToAddress(addr));
                }
            }
            Ok(())
        }
        else {
            Ok(())
        }
        // else trying to write to ROM
        //error!("Trying to write to ROM at {:#06X}", addr);
    }

    // when PPU needs to access its own memory on the bus that would otherwise be blocked for CPU
    pub fn direct_ppu_read(&self, ppu: &PPU, addr: u16) {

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
