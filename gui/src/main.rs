use std::{cell::RefCell, collections::VecDeque, f32, io::LineWriter, ops::BitAnd, rc::Rc, sync::{mpsc::{self, Receiver, SyncSender}, Arc}, thread};

use egui::{epaint::TextureManager, load::SizedTexture, vec2, Color32, ColorImage, Context, FontDefinitions, FontFamily, FontId, Image, ImageData, ImageSource, Key, Label, Layout, Margin, Pos2, Rect, RichText, Stroke, TextBuffer, TextureFilter, TextureOptions, Ui, Vec2, Widget, WidgetText};
use egui_file::FileDialog;
use log_console::MessageSenderLog;
use opcode_parser::parse_opcode_file;
use log::{error, info, trace, warn, Level, LevelFilter};
use simplelog::{Color, ColorChoice, CombinedLogger, Config, ConfigBuilder, TermLogger, TerminalMode, WriteLogger};
use GBEmu::{bus::{Bus, InterruptHandlers}, cartridge::Cart, clock::{self, Clock}, cpu::CPU, ppu::PPU, states::{GameBoyState, MemChunk}, timers::Timers};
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

    /*let mut test_img_bytes = [100u8; 64*3];
    test_img_bytes[101] = 255;
    let color_img = ColorImage::from_rgb([8, 8], &test_img_bytes);
    let img_data = ImageData::Color(Arc::new(color_img));*/

    

    let (sender_cpustate,rx_cpustate) = mpsc::sync_channel::<GameBoyState>(0);
    let (sender_clocksignal,rx_clocksignal) = mpsc::sync_channel::<(u16, u64)>(0);
    

    
    //clock.start(Some(sender_cpustate), Some(rx_clocksignal));
    let handler = thread::spawn(move || {

        let cart = Cart::load_file("C:\\Jeux\\emulation\\GB\\Dr. Mario (World) (Rev 1).gb".to_owned());
        //let cart = Cart::load_file(r"C:\Programmation\Rust\GBEmu\blargg_roms\07-jr,jp,call,ret,rst.gb".to_owned());
        //println!("{:?}", cart);
        println!("{:02X?}", &cart.bytes[0x00..0x10]);
        let mut bus = Bus::new(InterruptHandlers::new());
        bus.load_cartridge(cart);
        println!("{:02X?}", &bus.memory[0x4000..0x4010]);
        println!("init mem: {:02X?}", &bus.memory[0x0100..0x0110]);
        //bus.overwrite_from_file(0x0100,"bytecode.gbasm");
        //overwrite_memory(&mut bus);
        println!("after   : {:02X?}", &bus.memory[0x0100..0x0110]);
        let _ = &bus.memory[0x8000..0x8010].copy_from_slice(&[0x3C, 0x7E, 0x42, 0x42, 0x42, 0x42, 0x42, 0x42, 0x7E, 0x5E, 0x7E, 0x0A, 0x7C, 0x56, 0x38, 0x7C]);

        let opcode_file = parse_opcode_file("opcodes.json");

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

        /*cpu.pc = 0x0100;
        cpu.b = 0xFF;
        cpu.c = 0x01;
        cpu.write_hl(0x109);*/
        
        //let mut clock = Clock::new(clock::ClockMode::MessagePassingStep, &mut cpu);
        let mut clock = Clock::new(clock::ClockMode::MessagePassingStep, &mut cpu, &mut ppu, &mut timers);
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
    sender_clocksignal: SyncSender<(u16, u64)>,
    rx_cpustate: Receiver<GameBoyState>,

    gb_state: GameBoyState,

    rom_file_path: String,
    rom_file_dialog: Option<FileDialog>,
    custom_code_file_path: String,
    custom_code_file_dialog: Option<FileDialog>,

    skip_ticks: String,

    log_receiver: Receiver<String>,
    log_line_buffer: Vec<String>,
    log_size: usize, // number of lines to show

    additional_addr_watched: String,
    vram_tile0: ImageData,
    vram_tile1: ImageData,
    vram_tile2: ImageData,
    vram_tile3: ImageData,

}

impl MyEguiApp {
    fn new(cc: &eframe::CreationContext<'_>, 
        sender_clocksignal: SyncSender<(u16, u64)>, 
        rx_cpustate: Receiver<GameBoyState>, 
        log_receiver: Receiver<String>,
    ) -> Self {
        // Customize egui here with cc.egui_ctx.set_fonts and cc.egui_ctx.set_visuals.
        // Restore app state using cc.storage (requires the "persistence" feature).
        // Use the cc.gl (a glow::Context) to create graphics shaders and buffers that you can use
        // for e.g. egui::PaintCallback.
        Self{sender_clocksignal, rx_cpustate, gb_state: GameBoyState::default(),
            rom_file_path: "test1".to_owned(),
            rom_file_dialog: None,
            custom_code_file_path: "test2".to_owned(),
            custom_code_file_dialog: None,
            skip_ticks: "1".to_owned(),
            log_receiver: log_receiver,
            log_line_buffer: vec![],
            log_size: 500,
            additional_addr_watched: format!("{:04X}", 0xFF00),
            vram_tile0: ImageData::Color(Arc::new(ColorImage::example())),
            vram_tile1: ImageData::Color(Arc::new(ColorImage::example())),
            vram_tile2: ImageData::Color(Arc::new(ColorImage::example())),
            vram_tile3: ImageData::Color(Arc::new(ColorImage::example())),
         }
    }

    fn render_bool(b: bool) ->  impl Into<WidgetText> {
        if b {
            RichText::new("1").background_color(Color32::GRAY).color(Color32::BLACK)
        } else {
            RichText::new("0")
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

                ui.horizontal(|ui| {

                    if ui.add(egui::Button::new("Tick clock [T]")).clicked() 
                        ||  ctx.input(|i| i.key_pressed(Key::T)) {
                        self.sender_clocksignal.send((
                            u16::from_str_radix( self.additional_addr_watched.as_str(), 16).unwrap(),
                            u64::from_str_radix(self.skip_ticks.as_str(), 10).unwrap()
                        )).unwrap();
                        self.gb_state = self.rx_cpustate.recv().unwrap();
                        let vram = &self.gb_state.vram_state;
                        self.vram_tile0 = image_data_from_vram(&vram.block0[0..16]);
                        self.vram_tile1 = image_data_from_vram(&vram.block0[16..32]);
                        self.vram_tile2 = image_data_from_vram(&vram.block0[32..48]);
                        self.vram_tile3 = image_data_from_vram(&vram.block0[48..64]);
                    }

                    ui.label("Skip: ");
                    let skip_tick_response = ui.add(egui::TextEdit::singleline(&mut self.skip_ticks));
                });
                

                egui::Grid::new("register_grid").min_col_width(70.).show(ui, |ui| {
                    ui.style_mut().override_font_id = Some(FontId { size: 15. , family: FontFamily::Monospace });
                    
                    ui.label("A");
                    ui.label(RichText::new(format!("{:#04X}", self.gb_state.cpu_state.a)).monospace());
                    ui.label("F");
                    ui.vertical_centered(|ui| {
                        ui.horizontal(|ui| {
                            ui.label("Z");
                            ui.label("N");
                            ui.label("H");
                            ui.label("C");
                        });
                        ui.horizontal(|ui| {
                            ui.label(MyEguiApp::render_bool(self.gb_state.cpu_state.f.z()));
                            ui.label(MyEguiApp::render_bool(self.gb_state.cpu_state.f.n()));
                            ui.label(MyEguiApp::render_bool(self.gb_state.cpu_state.f.h()));
                            ui.label(MyEguiApp::render_bool(self.gb_state.cpu_state.f.c()));
                        });

                        ui.style_mut().override_font_id = Some(FontId { size: 12. , family: FontFamily::Monospace });
                        ui.label(RichText::new(format!("{}", self.gb_state.cpu_state.f)).monospace());
                    });
                    
                    ui.end_row();
                    ui.label("B");
                    ui.label(RichText::new(format!("{:#04X}", self.gb_state.cpu_state.b)).monospace());
                    ui.label("C");
                    ui.label(RichText::new(format!("{:#04X}", self.gb_state.cpu_state.c)).monospace());
                    ui.end_row();
                    ui.label("D");
                    ui.label(RichText::new(format!("{:#04X}", self.gb_state.cpu_state.d)).monospace());
                    ui.label("E");
                    ui.label(RichText::new(format!("{:#04X}", self.gb_state.cpu_state.e)).monospace());
                    ui.end_row();
                    ui.label("H");
                    ui.label(RichText::new(format!("{:#04X}", self.gb_state.cpu_state.h)).monospace());
                    ui.label("L");
                    ui.label(RichText::new(format!("{:#04X}", self.gb_state.cpu_state.l)).monospace());
                    ui.end_row();
                    ui.label("SP");
                    ui.label(RichText::new(format!("{:#06X}", self.gb_state.cpu_state.sp)).monospace());
                    ui.label("PC");
                    ui.label(RichText::new(format!("{:#06X}", self.gb_state.cpu_state.pc)).monospace());
                    ui.end_row();
                    ui.label("IME");
                    ui.label(MyEguiApp::render_bool(self.gb_state.cpu_state.ime));
                    ui.label("IE");
                    ui.label(RichText::new(format!("{:010b}", self.gb_state.cpu_state.ie_reg)).monospace());
                    ui.end_row();
                    ui.label("TIMA");
                    ui.label(RichText::new(format!("{:#04X}", self.gb_state.cpu_state.tima_reg)).monospace());
                    ui.label("IF");
                    ui.label(RichText::new(format!("{:010b}", self.gb_state.cpu_state.if_reg)).monospace());
                    ui.end_row();

                    //ui.style_mut().override_font_id = Some(FontId { size: 12. , family: FontFamily::Monospace });

                    ui.label("Intern.\nbuf.");
                    ui.label(RichText::new(format!("{}", 
                        self.gb_state.cpu_state.buffer.iter()
                            .enumerate()
                            .map(|(i, element)| format!("{}: {:#04X}", i, element) )
                            .collect::<Vec<String>>()
                            .join("\n"))
                        ).monospace());

                    ui.label("Current\ninstr");
                    ui.label(RichText::new(match self.gb_state.cpu_state.current_instr {
                        GBEmu::cpu::CurrentInstruction::Unprefixed(v) => format!("{:#04X}", v),
                        GBEmu::cpu::CurrentInstruction::CBPrefixed(v) => format!("CB-{:#04X}", v),
                    }));
                    ui.end_row();
                
                });


                // memory
                ui.add_space(5.);
                ui.label("PC addr area");
                Self::memchunk_widget(ui, "pc_mem_grid", &self.gb_state.cpu_state.pc_surrounding_mem);  
                ui.add_space(5.);  
                ui.label("SP addr area");
                Self::memchunk_widget(ui, "sp_mem_grid", &self.gb_state.cpu_state.sp_surrounding_mem);   

                ui.add_space(5.);
                ui.horizontal(|ui| {
                    ui.label("Watch address: ");
                    ui.add(egui::TextEdit::singleline(&mut self.additional_addr_watched));
                });
                Self::memchunk_widget(ui, "additional_mem_grid", &self.gb_state.cpu_state.add_addr_surrounding_mem);              


            });

        });

        egui::TopBottomPanel::bottom("bottom_panel")
            .min_height(300.)
            .show(ctx, |ui| {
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

        egui::SidePanel::right("graphics_panel").min_width(300.).show(ctx, |ui| {
            //ui.add(egui::Image::from_texture());
            //let color_img = ColorImage::example();

            //let actual_img = ColorImage::from_rgba_premultiplied([2, 1], &[0, 255, 0, 60, 1, 0, 0, 120]);
            //ui.label(format!("{:?}", actual_img.pixels));

            
            //ctx.tex_manager().read().alloc("test".to_owned(), img_data, TextureOptions::default());
            egui::Grid::new("graphics_register_grid")/*.min_col_width(70.)*/.show(ui, |ui| {
                ui.style_mut().override_font_id = Some(FontId { size: 15. , family: FontFamily::Monospace });
                
                ui.label("LCDC");
                render_u8_as_bools(ui, self.gb_state.ppu_state.lcdc);
                ui.end_row();
                ui.label("STAT");
                render_u8_as_bools(ui, self.gb_state.ppu_state.stat);
                ui.end_row();
                ui.label("X");
                ui.label(RichText::new(format!("{}", self.gb_state.ppu_state.line_tick)));
                ui.label("Mode");
                ui.label(RichText::new(format!("{}", match self.gb_state.ppu_state.stat & 0x03 {
                    0 => "Hblank",
                    1 => "Vblank",
                    2 => "OAM",
                    3 => "Pixel",
                    _ => panic!("should not happen")
                })));
                ui.end_row();
                ui.label("LY");
                ui.label(RichText::new(format!("{}", self.gb_state.ppu_state.ly)));
                ui.label("LYC");
                ui.label(RichText::new(format!("{}", self.gb_state.ppu_state.lyc)));
            });




            ui.add_space(15.);
            ui.horizontal(|ui| {
                let mut tex_options = TextureOptions::default();
                tex_options.magnification = TextureFilter::Nearest;
                ui.add(display_img(ctx, self.vram_tile0.clone(), tex_options, "im0"));
                ui.add(display_img(ctx, self.vram_tile1.clone(), tex_options, "im1"));
                ui.add(display_img(ctx, self.vram_tile2.clone(), tex_options, "im2"));
                ui.add(display_img(ctx, self.vram_tile3.clone(), tex_options, "im3"));
            });

        });

        egui::TopBottomPanel::bottom("graphics2")
            .min_height(50.)
            .show(ctx, |ui| {
            ui.label("FIFO Panel");
        });


        egui::CentralPanel::default().show(ctx, |ui| {

            let color_img = ColorImage::from_gray([256, 256], &*self.gb_state.screen);
            let screen_img_data = ImageData::Color(Arc::new(color_img));
            let mut tex_options = TextureOptions::default();
            tex_options.magnification = TextureFilter::Nearest;
            let tex_handle = ctx.load_texture("screen", screen_img_data, tex_options);
            let img_src = ImageSource::Texture(SizedTexture::from_handle(&tex_handle));

            let screen_size = 512.;
            //ui.horizontal(|ui| {
            ui.add(
                /*Rect {
                    min: Pos2 { x: 0.0, y: 0.0 },
                    max: Pos2 { x: screen_size, y: screen_size },
                },*/
                Image::new(img_src).fit_to_exact_size([screen_size, screen_size].into()),
            );
            
            //});
       });

   }
}

fn decode_vram_data_to_rgb(tile_data: &[u8]) -> [u8; 64*3] {
    if tile_data.len() != 16 {
        error!("Tile data len not matching 16");
    }

    let palette = [0, 80, 160, 240];

    let mut rgb_index = 0;
    let mut result = [0u8; 64*3];
    for i in (0..16).step_by(2) {
        let mut lo = tile_data[i];
        let mut hi = tile_data[i+1];

        for _ in 0..8 {
            // get leftmost bit
            let lo_shift = (lo & 0b1000_0000).rotate_left(1);
            let hi_shift = (hi & 0b1000_0000).rotate_left(1) << 1;
            let combined = hi_shift | lo_shift; // is between 0-3

            let color = palette[combined as usize];
            result[rgb_index] = color;
            result[rgb_index+1] = color;
            result[rgb_index+2] = color;

            rgb_index += 3;
            lo = lo << 1;
            hi = hi << 1;
        }
    }

    return result;
}

fn image_data_from_vram(tile_data: &[u8]) -> ImageData {
    let rgb_vals = decode_vram_data_to_rgb(tile_data);
    let color_img = ColorImage::from_rgb([8, 8], &rgb_vals);
    return ImageData::Color(Arc::new(color_img));
}

fn display_img(ctx: &Context, img: ImageData, tex_options: TextureOptions, id: impl Into<String>) -> impl Widget {
    let tex_handle = ctx.load_texture(id, img, tex_options);
    let img_src = ImageSource::Texture(SizedTexture::from_handle(&tex_handle));
    Image::new(img_src).fit_to_exact_size([32., 32.].into())
}

fn render_u8_as_bools(ui: &mut Ui, val: u8) {
    ui.horizontal(|ui| {
        ui.style_mut().spacing.item_spacing  = Vec2::new(1., 1.);
        ui.label(MyEguiApp::render_bool((val & 0b1000_0000) > 0));
        ui.label(MyEguiApp::render_bool((val & 0b0100_0000) > 0));
        ui.label(MyEguiApp::render_bool((val & 0b0010_0000) > 0));
        ui.label(MyEguiApp::render_bool((val & 0b0001_0000) > 0));
        ui.label(MyEguiApp::render_bool((val & 0b0000_1000) > 0));
        ui.label(MyEguiApp::render_bool((val & 0b0000_0100) > 0));
        ui.label(MyEguiApp::render_bool((val & 0b0000_0010) > 0));
        ui.label(MyEguiApp::render_bool((val & 0b0000_0001) > 0));     
    });
}