use std::{fs::File, io::Read, path::Path};

use cpu::Freg;
use log::{trace, Level, LevelFilter};
use opcode_parser::parse_opcode_file;
use simplelog::{Color, ColorChoice, Config, ConfigBuilder, TermLogger, TerminalMode};

use crate::{bus::Bus, cartridge::Cart, clock::Clock, cpu::CPU};

mod cartridge;
mod bus;
mod clock;
mod cpu;
mod cpu_arithmetic;

fn main() {
    println!("Hello, world!");
    let config = ConfigBuilder::new()
        .set_level_color(Level::Trace, Some(Color::Black))
        .build();
    TermLogger::init(
        LevelFilter::Trace,
        config,
        TerminalMode::Stdout,
        ColorChoice::Auto,
    ).unwrap();

    let cart = Cart::load_file("C:\\Jeux\\emulation\\GB\\Tetris (World) (Rev 1).gb".to_owned());
    //println!("{:?}", cart);
    println!("{:02X?}", &cart.bytes[0x00..0x10]);
    let mut bus = Bus::new();
    bus.load_cartridge(cart);
    println!("{:02X?}", &bus.memory[0x4000..0x4010]);
    println!("init mem: {:02X?}", &bus.memory[0x0100..0x0110]);
    bus.overwrite_from_file(0x0100,"test_code.gbasm");
    //overwrite_memory(&mut bus);
    println!("after   : {:02X?}", &bus.memory[0x0100..0x0110]);

    let opcode_file = parse_opcode_file("opcodes.json");
    println!("{}", opcode_file.unprefixed.get("0x00").unwrap());
    println!("{}", opcode_file.unprefixed.get("0x01").unwrap());
    println!("{}", opcode_file.unprefixed.get("0x02").unwrap());
    println!("{}", opcode_file.unprefixed.get("0x04").unwrap());
    println!("{}", opcode_file.unprefixed.get("0xD0").unwrap());

    let mut cpu = CPU::new(&mut bus, &opcode_file);
    //cpu.tick();
    println!("{}", cpu.f);
    //cpu.f = Freg::from(u8::from(0b01100010));
    //println!("{}", cpu.f);
    //cpu.f.set_other(0b00010000); // error value out of bound
    //println!("{:?}", cpu.f);

    cpu.pc = 0x0100;
    cpu.b = 0xFF;
    cpu.c = 0x01;
    cpu.write_hl(0x107);
    let mut clock = Clock::new(clock::ClockMode::Step, &mut cpu);
    clock.start();
}


fn overwrite_memory(bus: &mut Bus) {
    bus.memory[0x0100] = 0x00;
    bus.memory[0x0101] = 0x88;
    bus.memory[0x0102] = 0x89;
    bus.memory[0x0103] = 0x89;
    bus.memory[0x0104] = 0x91;
    bus.memory[0x0105] = 0x96;
    bus.memory[0x0106] = 0x00;
    bus.memory[0x0107] = 0x05;
}
