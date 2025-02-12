use std::{sync::mpsc::{self, Receiver, SyncSender}, thread};

use eframe::egui;
use egui::{Layout, Pos2, Rect};
use opcode_parser::parse_opcode_file;
use log::{info, trace, Level, LevelFilter};
use simplelog::{Color, ColorChoice, Config, ConfigBuilder, TermLogger, TerminalMode};
use GBEmu::{bus::Bus, cartridge::Cart, clock::{self, Clock}, cpu::{CPUState, CPU}};

//use crate::{Bus, Cart, Clock, CPU};


fn main() {

    println!("Hello, world!");
    let config = ConfigBuilder::new()
        .set_level_color(Level::Trace, Some(Color::Black))
        .add_filter_ignore_str("eframe")
        .add_filter_ignore_str("egui")
        .build();
    TermLogger::init(
        LevelFilter::Trace,
        config,
        TerminalMode::Stdout,
        ColorChoice::Auto,
    ).unwrap();

    

    let (sender_cpustate,rx_cpustate) = mpsc::sync_channel::<CPUState>(0);
    let (sender_clocksignal,rx_clocksignal) = mpsc::sync_channel::<u8>(0);
    

    
    //clock.start(Some(sender_cpustate), Some(rx_clocksignal));
    let handler = thread::spawn(move || {

        let cart = Cart::load_file("C:\\Jeux\\emulation\\GB\\Tetris (World) (Rev 1).gb".to_owned());
        //println!("{:?}", cart);
        println!("{:02X?}", &cart.bytes[0x00..0x10]);
        let mut bus = Bus::new();
        bus.load_cartridge(cart);
        println!("{:02X?}", &bus.memory[0x4000..0x4010]);
        println!("init mem: {:02X?}", &bus.memory[0x0100..0x0110]);
        bus.overwrite_from_file(0x0100,"bytecode.gbasm");
        //overwrite_memory(&mut bus);
        println!("after   : {:02X?}", &bus.memory[0x0100..0x0110]);

        let opcode_file = parse_opcode_file("opcodes.json");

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
        cpu.write_hl(0x109);
        
        let mut clock = Clock::new(clock::ClockMode::MessagePassingStep, &mut cpu);
        clock.start(Some(sender_cpustate), Some(rx_clocksignal));
    });



    let native_options = eframe::NativeOptions::default();
    let _ = eframe::run_native(
        "My egui App", 
        native_options, Box::new(|cc| Ok(Box::new(MyEguiApp::new(cc, sender_clocksignal, rx_cpustate)))));
}

struct MyEguiApp {
    sender_clocksignal: SyncSender<u8>,
    rx_cpustate: Receiver<CPUState>,

    cpu_state: CPUState,

}

impl MyEguiApp {
    fn new(cc: &eframe::CreationContext<'_>, sender_clocksignal: SyncSender<u8>, rx_cpustate: Receiver<CPUState>) -> Self {
        // Customize egui here with cc.egui_ctx.set_fonts and cc.egui_ctx.set_visuals.
        // Restore app state using cc.storage (requires the "persistence" feature).
        // Use the cc.gl (a glow::Context) to create graphics shaders and buffers that you can use
        // for e.g. egui::PaintCallback.
        Self{sender_clocksignal, rx_cpustate, cpu_state: CPUState::default() }
    }
}

impl eframe::App for MyEguiApp {

    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        egui::SidePanel::right("right_control_panel").show(ctx, |ui| {
            ui.vertical(|ui| {

                if ui.add(egui::Button::new("Tick clock")).clicked() {
                    self.sender_clocksignal.send(1).unwrap();
                    self.cpu_state = self.rx_cpustate.recv().unwrap();
                }

                egui::Grid::new("register_grid").show(ui, |ui| {
                    ui.label("A");
                    ui.label(format!("{:#04X}", self.cpu_state.a));
                    ui.label("F");
                    ui.label(format!("{}", self.cpu_state.f));
                    ui.end_row();
                    ui.label("B");
                    ui.label(format!("{:#04X}", self.cpu_state.b));
                    ui.label("C");
                    ui.label(format!("{:#04X}", self.cpu_state.c));
                    ui.end_row();
                    ui.label("D");
                    ui.label(format!("{:#04X}", self.cpu_state.d));
                    ui.label("E");
                    ui.label(format!("{:#04X}", self.cpu_state.e));
                    ui.end_row();
                    ui.label("H");
                    ui.label(format!("{:#04X}", self.cpu_state.h));
                    ui.label("L");
                    ui.label(format!("{:#04X}", self.cpu_state.l));
                    ui.end_row();
                    ui.label("SP");
                    ui.label(format!("{:#06X}", self.cpu_state.sp));
                    ui.end_row();
                    ui.label("PC");
                    ui.label(format!("{:#06X}", self.cpu_state.pc));
                    ui.end_row();
                
                });
            });

         });

        egui::CentralPanel::default().show(ctx, |ui| {

            ui.horizontal(|ui| {
                ui.put(
                    Rect {
                        min: Pos2 { x: 0.0, y: 0.0 },
                        max: Pos2 { x: 250.0, y: 100.0 },
                    },
                    egui::Label::new("Screen"),
                );
            
            });

            
        
       });
   }
}