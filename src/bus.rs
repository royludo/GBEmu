use std::{fs::File, io::Read, path::Path};

use log::{debug, error, trace};

use crate::cartridge::Cart;

#[derive(Debug)]
pub struct Bus {
    // entry point at 0x0100
    pub memory: [u8; 1 << 16]

}

impl Bus {
    pub fn new() -> Self {
        return Bus { memory: [0; 1 << 16] };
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

    pub fn mem_read(&self, addr: u16) -> u8 {
        let byte_read = self.memory[addr as usize];
        debug!("Reading bus at {:#06X}: {:#04X}", addr, byte_read);
        return byte_read;
    }

    pub fn mem_write(&mut self, addr: u16, val: u8) {
        debug!("Writing to bus at {:#06X}: {:#04X}", addr, val);
        if addr > 0x7FFF {
            self.memory[addr as usize] = val;
        }
        // else trying to write to ROM
        //error!("Trying to write to ROM at {:#06X}", addr);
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
