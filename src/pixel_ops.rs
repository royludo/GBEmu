use std::{cell::RefCell, collections::VecDeque, rc::Rc};

use log::{trace, warn};

use crate::bus::Bus;


#[derive(Debug)]
pub struct Pixel {
    pub color: u8, // 0-3, sprite base color info
    pub palette: bool, // = OBP0 or OBP1, bit 4 of OAM byte 3
    pub bg_priority: bool // only for sprite/object, = bit 7 of OAM byte 3
}

/*
    runs every clock cycle
*/
#[derive(Debug)]
pub struct PixelFIFO<'a> {
    pub fifo: VecDeque<Pixel>, // max 16 pixels
    pub bus: &'a Rc<RefCell<Bus>>,
}
impl<'a> PixelFIFO<'a> {
    pub fn new(bus: &'a Rc<RefCell<Bus>>) -> Self {
        return PixelFIFO { fifo: VecDeque::with_capacity(16), bus };
    }
}


/*
    runs every 2 clock cycle, like the PPU
*/
#[derive(Debug)]
pub struct PixelFetcher<'a> {
    pub bus: &'a Rc<RefCell<Bus>>,
    pub ly: u8,
    pub tile_grid_x: u8, // 0-31
    pub scx: u8,
    pub scy: u8,
    pub step: PixelFetcherStep,
    pub tile_map_addr: u16,
    pub tile_x: u8,
    pub tile_y: u8,
    //pub tile_addr: u16,
}
impl<'a> PixelFetcher<'a> {
    pub fn new(bus: &'a Rc<RefCell<Bus>>) -> Self {
        return PixelFetcher { 
            bus,
            ly: 0,
            tile_grid_x: 0,
            scx: 0,
            scy: 0,
            step: PixelFetcherStep::GetTileAddr,
            tile_map_addr: 0x9800,
            tile_x: 0,
            tile_y: 0,
            //tile_addr: 0,
        };
    }

    pub fn start_line(&mut self, ly: u8, scx: u8, scy: u8) {
        self.ly = ly;
        self.tile_grid_x = 0;
        self.scx = scx;
        self.scy = scy;
        self.step = PixelFetcherStep::GetTileAddr;
    }

    pub fn do_work(&mut self) {
        match self.step {
            PixelFetcherStep::GetTileAddr => {
                let tilemap_x = ((self.scx / 8) + self.tile_grid_x) & 0x1F;
                let tilemap_y = (self.ly + self.scy) & 0xFF;
                let offset_y = 32 * (tilemap_y / 8);
                let final_addr = (tilemap_x as u16 + offset_y as u16) & 0x3FF;
                trace!("tilemap x: {} y: {} offset_y: {} finaladdr: {}", tilemap_x, tilemap_y, offset_y, final_addr);

                let tile_id = self.bus.borrow().direct_pixfetcher_read(&self, self.tile_map_addr);
                let tile_addr = 0x8000 | ((tile_id as u16) << 8);
                //self.step = PixelFetcherStep::GetTileDataLo(tile_addr);
                self.tile_grid_x += 1;

            },
            PixelFetcherStep::GetTileDataLo(tile_addr) => {

            },
            PixelFetcherStep::GetTileDataHi(tile_addr) => {

            },
            PixelFetcherStep::Sleep => {

            },
            PixelFetcherStep::Push => {

            },
        }


    }
}

#[derive(Debug)]
pub enum PixelFetcherStep {
    GetTileAddr,
    GetTileDataLo(u16),
    GetTileDataHi(u16),
    Sleep,
    Push
}