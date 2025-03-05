use std::{cell::RefCell, fs::File, io::Read, path::{Path, PathBuf}, rc::Rc, sync::mpsc};

use log::{trace, Level, LevelFilter};
use opcode_parser::parse_opcode_file;
use simplelog::{Color, ColorChoice, Config, ConfigBuilder, TermLogger, TerminalMode};

use GBEmu::{bus::{Bus, InterruptHandlers}, cartridge::Cart, clock::{self, Clock}, cpu::{self, CPU}, ppu::PPU, timers::Timers};

const blargg1: &str = "01-special";
const blargg2: &str = "02-interrupts";
const blargg3: &str = "03-op sp,hl";
const blargg4: &str = "04-op r,imm";
const blargg5: &str = "05-op rp";
const blargg6: &str = "06-ld r,r";
const blargg7: &str = "07-jr,jp,call,ret,rst"; // infinite loop because RST cannot be tested
const blargg8: &str = "08-misc instrs";
const blargg9: &str = "09-op r,r";
const blargg10: &str = "10-bit ops";
const blargg11: &str = "11-op a,(hl)";

const blargg_interrupt_time: &str = "interrupt_time"; // ?
const blargg_instr_timing: &str = "instr_timing";

const blargg_mem_timing1: &str = "01-read_timing";
const blargg_mem_timing2: &str = "02-write_timing";
const blargg_mem_timing3: &str = "03-modify_timing";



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

    //let cart = Cart::load_file("C:\\Jeux\\emulation\\GB\\Tetris (World) (Rev 1).gb".to_owned());
    let mut cartridge_path = PathBuf::new().join(".\\").join("blargg_roms").join(blargg_mem_timing3);
    cartridge_path.set_extension("gb");
    println!("{:?}", cartridge_path.as_os_str());
    let cart = Cart::load_file(cartridge_path.as_os_str());
    //println!("{:?}", cart);
    println!("{:02X?}", &cart.bytes[0x00..0x10]);
    //let mut bus = Bus::new(InterruptHandlers::new(None, None, Some(|a| a == 0xDEF9), None));
    //let mut bus = Bus::new(InterruptHandlers::default().with_read_addr_interrupt(|a| a == 0xDEF9));
    let mut bus = Bus::new(InterruptHandlers::new());
    bus.load_cartridge(cart);
    println!("{:02X?}", &bus.memory[0x4000..0x4010]);
    println!("init mem: {:02X?}", &bus.memory[0x0100..0x0110]);
    //bus.overwrite_from_file(0x0100,"bytecode.gbasm");
    println!("after   : {:02X?}", &bus.memory[0x0100..0x0110]);

    let opcode_file = parse_opcode_file("opcodes.json");
    println!("{}", opcode_file.unprefixed.get("0x00").unwrap());
    println!("{}", opcode_file.unprefixed.get("0x01").unwrap());
    println!("{}", opcode_file.unprefixed.get("0x02").unwrap());
    println!("{}", opcode_file.unprefixed.get("0x04").unwrap());
    println!("{}", opcode_file.unprefixed.get("0xD0").unwrap());

    let bus_cell = Rc::new(RefCell::new(bus));
    let mut cpu = CPU::new(&bus_cell, &opcode_file);
    let mut ppu = PPU::new(&bus_cell);
    let mut timers = Timers::new(&bus_cell);
    //cpu.tick();
    println!("{}", cpu.f);
    //cpu.f = Freg::from(u8::from(0b01100010));
    //println!("{}", cpu.f);
    //cpu.f.set_other(0b00010000); // error value out of bound
    //println!("{:?}", cpu.f);

    cpu.pc = 0x0100;
    /*cpu.b = 0xFF;
    cpu.c = 0x01;
    cpu.write_hl(0x109);*/
    //let mut clock = Clock::new(clock::ClockMode::Step, &mut cpu);
    let mut clock = Clock::new(clock::ClockMode::Step, &mut cpu, &mut ppu, &mut timers);
    clock.start(None, None);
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
