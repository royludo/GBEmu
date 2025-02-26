use std::{collections::VecDeque, f32, io::LineWriter, sync::mpsc::{self, Receiver, SyncSender}, thread};

use eframe::egui;
use egui::{vec2, Color32, FontDefinitions, FontFamily, FontId, Key, Label, Layout, Margin, Pos2, Rect, RichText, Stroke, Ui, Vec2, WidgetText};
use egui_file::FileDialog;
use log_console::MessageSenderLog;
use opcode_parser::parse_opcode_file;
use log::{info, trace, Level, LevelFilter};
use simplelog::{Color, ColorChoice, CombinedLogger, Config, ConfigBuilder, TermLogger, TerminalMode, WriteLogger};
use GBEmu::{bus::{Bus, InterruptHandlers}, cartridge::Cart, clock::{self, Clock}, cpu::{CPUState, MemChunk, CPU}};
use std::{
    ffi::OsStr,
    path::{Path, PathBuf},
};

mod log_console;


fn main() {

    println!("Hello, world!");
    let (logconsole, log_receiver) = MessageSenderLog::new_linewriter_wrapped();
    let config = ConfigBuilder::new()
        .set_level_color(Level::Trace, Some(Color::Black))
        .add_filter_ignore_str("eframe")
        .add_filter_ignore_str("egui")
        .build();
    CombinedLogger::init(vec![
        TermLogger::new(
            LevelFilter::Trace,
            config.clone(),
            TerminalMode::Stdout,
            ColorChoice::Auto,
        ),
        WriteLogger::new(
            LevelFilter::Trace,
            config,
            logconsole)
        
    ]).unwrap();
    /*TermLogger::init(
        LevelFilter::Trace,
        config,
        TerminalMode::Stdout,
        ColorChoice::Auto,
    ).unwrap();*/

    

    let (sender_cpustate,rx_cpustate) = mpsc::sync_channel::<CPUState>(0);
    let (sender_clocksignal,rx_clocksignal) = mpsc::sync_channel::<u16>(0);
    

    
    //clock.start(Some(sender_cpustate), Some(rx_clocksignal));
    let handler = thread::spawn(move || {

        //let cart = Cart::load_file("C:\\Jeux\\emulation\\GB\\Tetris (World) (Rev 1).gb".to_owned());
        let cart = Cart::load_file(r"C:\Programmation\Rust\GBEmu\blargg_roms\07-jr,jp,call,ret,rst.gb".to_owned());
        //println!("{:?}", cart);
        println!("{:02X?}", &cart.bytes[0x00..0x10]);
        let mut bus = Bus::new(InterruptHandlers::new());
        bus.load_cartridge(cart);
        println!("{:02X?}", &bus.memory[0x4000..0x4010]);
        println!("init mem: {:02X?}", &bus.memory[0x0100..0x0110]);
        //bus.overwrite_from_file(0x0100,"bytecode.gbasm");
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

        /*cpu.pc = 0x0100;
        cpu.b = 0xFF;
        cpu.c = 0x01;
        cpu.write_hl(0x109);*/
        
        //let mut clock = Clock::new(clock::ClockMode::MessagePassingStep, &mut cpu);
        let mut clock = Clock::new(clock::ClockMode::MessagePassingStep, &mut cpu);
        clock.start(Some(sender_cpustate), Some(rx_clocksignal));
    });



    let mut native_options = eframe::NativeOptions::default();
    native_options.viewport = native_options.viewport.with_inner_size(Vec2::from([1200., 600.]));
    //native_options.viewport;
    let _ = eframe::run_native(
        "My egui App", 
        native_options, Box::new(|cc| Ok(Box::new(MyEguiApp::new(
            cc, 
            sender_clocksignal, 
            rx_cpustate,
            log_receiver,
        )))));
}

struct MyEguiApp {
    sender_clocksignal: SyncSender<u16>,
    rx_cpustate: Receiver<CPUState>,

    cpu_state: CPUState,

    rom_file_path: String,
    rom_file_dialog: Option<FileDialog>,
    custom_code_file_path: String,
    custom_code_file_dialog: Option<FileDialog>,

    log_receiver: Receiver<String>,
    log_line_buffer: Vec<String>,
    log_size: usize, // number of lines to show

    additional_addr_watched: String,

}

impl MyEguiApp {
    fn new(cc: &eframe::CreationContext<'_>, sender_clocksignal: SyncSender<u16>, rx_cpustate: Receiver<CPUState>, log_receiver: Receiver<String>) -> Self {
        // Customize egui here with cc.egui_ctx.set_fonts and cc.egui_ctx.set_visuals.
        // Restore app state using cc.storage (requires the "persistence" feature).
        // Use the cc.gl (a glow::Context) to create graphics shaders and buffers that you can use
        // for e.g. egui::PaintCallback.
        Self{sender_clocksignal, rx_cpustate, cpu_state: CPUState::default(),
            rom_file_path: "test1".to_owned(),
            rom_file_dialog: None,
            custom_code_file_path: "test2".to_owned(),
            custom_code_file_dialog: None,
            log_receiver: log_receiver,
            log_line_buffer: vec![],
            log_size: 500,
            additional_addr_watched: format!("{:04X}", 0xFF00),
         }
    }

    fn memchunk_widget(ui: &mut Ui, id_salt: impl std::hash::Hash, memchunk: &MemChunk) {
        ui.style_mut().spacing.interact_size = Vec2::new(1., 1.);
        // TODO refactor into reusable component
        egui::Frame::new().stroke(Stroke::new(1., Color32::DARK_GRAY)).inner_margin(Margin::same(5)).show(ui, |ui| {
            egui::Grid::new(id_salt).spacing(Vec2::new(3.,5.)).show(ui, |ui| {
                
                ui.style_mut().override_font_id = Some(FontId { size: 10. , family: FontFamily::Monospace });
                
                let MemChunk{
                    bytes: pc_mem, 
                    current_addr_index: pc_i, 
                    chunk_start: start_row_addr } = memchunk;
                for (i, val) in pc_mem.iter().enumerate() {
                    if i % 16 == 0 {
                        ui.label(RichText::new(format!("{:#06X}| ", *start_row_addr as usize + (i/16) * 16)).monospace());
                    }
                    // middle separation
                    let space_added = if (i % 16) == 7 {
                        " "
                    } else {
                        ""
                    };

                    ui.label( if i == *pc_i as usize {
                        RichText::new(format!("{:02X}{}", val, space_added)).monospace()
                            .background_color(Color32::GRAY).color(Color32::BLACK)
                    } else {
                        RichText::new(format!("{:02X}{}", val, space_added)).monospace()
                    });
                    if i % 16 == 15 {
                        ui.end_row();
                    }
                }
            });
        });
    }
}

impl eframe::App for MyEguiApp {

    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {

        // update log console buffer
        while let Ok(line) = self.log_receiver.try_recv() {
            self.log_line_buffer.push(line);
        }
        

        egui::TopBottomPanel::top("top_panel").show(ctx, |ui| {
            ui.horizontal(|ui| {

                if (ui.button("Open")).clicked() {
                    // Show only files with the extension "txt".
                    let filter = Box::new({
                        let ext = Some(OsStr::new("gb"));
                        move |path: &Path| -> bool { path.extension() == ext }
                    });
                    let mut dialog = FileDialog::open_file(Some(PathBuf::from(r"C:\Jeux\emulation\GB")))
                        .show_files_filter(filter);
                    dialog.open();
                    self.rom_file_dialog = Some(dialog);
                }
            
                // is file popup open, file choosing process ongoing ?
                if let Some(dialog) = &mut self.rom_file_dialog {
                    if dialog.show(ctx).selected() {
                        if let Some(file) = dialog.path() {
                            self.rom_file_path = file.to_path_buf()
                                .into_os_string()
                                .into_string()
                                .expect("File path should be returned by dialog");
                        }
                    }
                }

                let response = ui.add(egui::TextEdit::singleline(&mut self.rom_file_path));

                if (ui.button("Load ROM")).clicked() {

                }




                if (ui.button("Open")).clicked() {
                    // Show only files with the extension "txt".
                    let filter = Box::new({
                        let ext = Some(OsStr::new("txt"));
                        move |path: &Path| -> bool { path.extension() == ext }
                    });
                    let mut dialog = FileDialog::open_file(Some(PathBuf::from(r"C:\Programmation\Rust\GBEmu")))
                        .show_files_filter(filter);
                    dialog.open();
                    self.custom_code_file_dialog = Some(dialog);
                }
            
                // is file popup open, file choosing process ongoing ?
                if let Some(dialog) = &mut self.custom_code_file_dialog {
                    if dialog.show(ctx).selected() {
                        if let Some(file) = dialog.path() {
                            self.custom_code_file_path = file.to_path_buf()
                                .into_os_string()
                                .into_string()
                                .expect("File path should be returned by dialog");
                        }
                    }
                }

                let response = ui.add(egui::TextEdit::singleline(&mut self.custom_code_file_path));

                if (ui.button("Load code")).clicked() {

                }


            });
        });



        egui::SidePanel::right("right_control_panel").min_width(300.).show(ctx, |ui| {
            ui.vertical(|ui| {

                if ui.add(egui::Button::new("Tick clock [T]")).clicked() 
                    ||  ctx.input(|i| i.key_pressed(Key::T)) {
                    self.sender_clocksignal.send(
                        u16::from_str_radix( self.additional_addr_watched.as_str(), 16).unwrap()
                    ).unwrap();
                    self.cpu_state = self.rx_cpustate.recv().unwrap();
                }

                egui::Grid::new("register_grid").min_col_width(70.).show(ui, |ui| {
                    ui.style_mut().override_font_id = Some(FontId { size: 15. , family: FontFamily::Monospace });

                    fn _render_bool(b: bool) ->  impl Into<WidgetText> {
                        if b {
                            RichText::new("1").background_color(Color32::GRAY).color(Color32::BLACK)
                        } else {
                            RichText::new("0")
                        }
                    }
                    
                    ui.label("A");
                    ui.label(RichText::new(format!("{:#04X}", self.cpu_state.a)).monospace());
                    ui.label("F");
                    ui.vertical_centered(|ui| {
                        ui.horizontal(|ui| {
                            ui.label("Z");
                            ui.label("N");
                            ui.label("H");
                            ui.label("C");
                        });
                        ui.horizontal(|ui| {
                            ui.label(_render_bool(self.cpu_state.f.z()));
                            ui.label(_render_bool(self.cpu_state.f.n()));
                            ui.label(_render_bool(self.cpu_state.f.h()));
                            ui.label(_render_bool(self.cpu_state.f.c()));
                        });

                        ui.style_mut().override_font_id = Some(FontId { size: 12. , family: FontFamily::Monospace });
                        ui.label(RichText::new(format!("{}", self.cpu_state.f)).monospace());
                    });
                    
                    ui.end_row();
                    ui.label("B");
                    ui.label(RichText::new(format!("{:#04X}", self.cpu_state.b)).monospace());
                    ui.label("C");
                    ui.label(RichText::new(format!("{:#04X}", self.cpu_state.c)).monospace());
                    ui.end_row();
                    ui.label("D");
                    ui.label(RichText::new(format!("{:#04X}", self.cpu_state.d)).monospace());
                    ui.label("E");
                    ui.label(RichText::new(format!("{:#04X}", self.cpu_state.e)).monospace());
                    ui.end_row();
                    ui.label("H");
                    ui.label(RichText::new(format!("{:#04X}", self.cpu_state.h)).monospace());
                    ui.label("L");
                    ui.label(RichText::new(format!("{:#04X}", self.cpu_state.l)).monospace());
                    ui.end_row();
                    ui.label("SP");
                    ui.label(RichText::new(format!("{:#06X}", self.cpu_state.sp)).monospace());
                    ui.label("PC");
                    ui.label(RichText::new(format!("{:#06X}", self.cpu_state.pc)).monospace());
                    ui.end_row();
                    ui.label("IME");
                    ui.label(_render_bool(self.cpu_state.ime));
                    ui.end_row();

                    //ui.style_mut().override_font_id = Some(FontId { size: 12. , family: FontFamily::Monospace });

                    ui.label("Intern.\nbuf.");
                    ui.label(RichText::new(format!("{}", 
                        self.cpu_state.buffer.iter()
                            .enumerate()
                            .map(|(i, element)| format!("{}: {:#04X}", i, element) )
                            .collect::<Vec<String>>()
                            .join("\n"))
                        ).monospace());

                    ui.label("Current\ninstr");
                    ui.label(RichText::new(match self.cpu_state.current_instr {
                        GBEmu::cpu::CurrentInstruction::Unprefixed(v) => format!("{:#04X}", v),
                        GBEmu::cpu::CurrentInstruction::CBPrefixed(v) => format!("CB-{:#04X}", v),
                    }));
                    ui.end_row();
                
                });


                // memory
                ui.add_space(5.);
                ui.label("PC addr area");
                Self::memchunk_widget(ui, "pc_mem_grid", &self.cpu_state.pc_surrounding_mem);  
                ui.add_space(5.);  
                ui.label("SP addr area");
                Self::memchunk_widget(ui, "sp_mem_grid", &self.cpu_state.sp_surrounding_mem);   

                ui.add_space(5.);
                ui.horizontal(|ui| {
                    ui.label("Watch address: ");
                    ui.add(egui::TextEdit::singleline(&mut self.additional_addr_watched));
                });
                Self::memchunk_widget(ui, "additional_mem_grid", &self.cpu_state.add_addr_surrounding_mem);              


            });

        });

        egui::TopBottomPanel::bottom("bottom_panel")
            .min_height(300.)
            .show(ctx, |ui| {
            ui.label("Bottom Panel");
            egui::ScrollArea::both().stick_to_bottom(true).hscroll(true).min_scrolled_width(1500.).show(ui, |ui| {
                //ui.add_sized([200., 300.],
                ui.add(
                    egui::TextEdit::multiline(
                    &mut self.log_line_buffer.as_slice()[self.log_size.max(self.log_line_buffer.len())-self.log_size..].join(""))
                    //.clip_text(false)
                    //.min_size([1000., 1000.].into())
                    .desired_width(1000.0)
                    .font(FontId::monospace(15.))
                    /*.desired_rows(15)*/);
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