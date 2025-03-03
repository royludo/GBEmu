use std::{cell::RefCell, collections::VecDeque, rc::Rc};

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
}
impl<'a> PixelFetcher<'a> {
    pub fn new(bus: &'a Rc<RefCell<Bus>>) -> Self {
        return PixelFetcher { bus };
    }
}
