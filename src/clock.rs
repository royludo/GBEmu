use std::{io::{stdin, stdout, Read, Write}, sync::mpsc::{Receiver, SyncSender}, thread, time};

use log::{debug, error, info, trace, warn};

use crate::{cpu::CPU, errors::InterruptSignal, ppu::PPU, states::{CPUState, GameBoyState, PPUState, VRamState}, timers::Timers};



pub enum ClockMode {
    Step,
    Stop_at(u64),
    Goto_tick_then_Step(u64),
    Continuous(u64),
    Unlimited,
    MessagePassingStep,
    Goto_tick_then_MsgPassStep(u64),
    Break_on_PCaddr_then_MsgPassStep(u16),
}

pub struct Clock<'a> {
    pub tick_count: u64,
    pub mode: ClockMode,
    pub cpu: &'a mut CPU<'a>,
    pub ppu: &'a mut PPU<'a>,
    pub timers: &'a mut Timers<'a>,

}

impl<'a> Clock<'a> {
    pub fn new(mode: ClockMode, cpu: &'a mut CPU<'a>, ppu: &'a mut PPU<'a>, timers: &'a mut Timers<'a>) -> Self {
        return Clock{tick_count: 0, mode, cpu, ppu, timers};
    }

    pub fn start(&mut self, tx: Option<SyncSender<GameBoyState>>, rx: Option<Receiver<(u16, u64)>>) {
        match self.mode {
            ClockMode::Step => {
                loop {
                    if let Err(interrupt) = self.tick() {
                        self._print_interrupt_log(interrupt);
                        return;
                    }
                    pause();
                }
            },
            ClockMode::Stop_at(tick_number) => {
                while self.tick_count < tick_number {
                    if let Err(interrupt) = self.tick() {
                        self._print_interrupt_log(interrupt);
                        return;
                    }
                }
            },
            ClockMode::Goto_tick_then_Step(tick_number) => {
                while self.tick_count < tick_number {
                    if let Err(interrupt) = self.tick() {
                        self._print_interrupt_log(interrupt);
                        return;
                    }
                }
                loop {
                    if let Err(interrupt) = self.tick() {
                        self._print_interrupt_log(interrupt);
                        return;
                    }
                    pause();
                }
            },
            ClockMode::Continuous(tick_per_second) => {
                let time_interval = time::Duration::from_secs_f64(1.0 / tick_per_second as f64);
                loop {
                    if let Err(interrupt) = self.tick() {
                        self._print_interrupt_log(interrupt);
                        return;
                    }
                    thread::sleep(time_interval)
                }
            },
            ClockMode::Unlimited => {
                loop {
                    if let Err(interrupt) = self.tick() {
                        self._print_interrupt_log(interrupt);
                        return;
                    }
                }
            }
            ClockMode::MessagePassingStep => {
                let tx = tx.unwrap();
                let rx = rx.unwrap();
                loop {
                    if let Err(interrupt) = self.tick_mpsc(&tx, &rx) {
                        self._print_interrupt_log(interrupt);
                        return;
                    }
                    //pause();
                }
            },
            ClockMode::Goto_tick_then_MsgPassStep(tick_number) => {
                while self.tick_count < tick_number {
                    if let Err(interrupt) = self.tick() {
                        self._print_interrupt_log(interrupt);
                        return;
                    }
                }
                
                let tx = tx.unwrap();
                let rx = rx.unwrap();
                loop {
                    if let Err(interrupt) = self.tick_mpsc(&tx, &rx) {
                        self._print_interrupt_log(interrupt);
                        return;
                    }
                    //pause();
                }
            },
            ClockMode::Break_on_PCaddr_then_MsgPassStep(addr) => {
                while self.cpu.pc != addr {
                    if let Err(interrupt) = self.tick() {
                        self._print_interrupt_log(interrupt);
                        return;
                    }
                }
                
                let tx = tx.unwrap();
                let rx = rx.unwrap();
                loop {
                    if let Err(interrupt) = self.tick_mpsc(&tx, &rx) {
                        self._print_interrupt_log(interrupt);
                        return;
                    }
                    //pause();
                }
            },
            
            
        }
    }

    pub fn tick(&mut self) -> Result<(), InterruptSignal> {
        debug!("Tick clock {}", self.tick_count);
        //self.cpu.tick();
        //let op_result = self.cpu.do_work();
        self.cpu.do_work()?;
        self.ppu.do_work()?;
        self.timers.do_work()?;
        self.timers.do_work()?;
        self.ppu.do_work()?;
        self.timers.do_work()?;
        self.timers.do_work()?;

        // update cpu state accordingly
        /*self.cpu.pc += op_result.incr_pc as u16;
        for op in op_result.queue_micro_op {
            self.cpu.micro_op_queue.push_back(op);
        }*/

        // needed to intercept blargg test output
        /*let sc = self.cpu.bus.borrow().mem_read(0xFF02)?;
        if sc == 0x81 {
            let sb = self.cpu.bus.borrow().mem_read(0xFF01)?;
            print!("{}", sb as char);
            self.cpu.bus.borrow_mut().mem_write(0xFF02, 0x00)?;
        }*/

        /*if self.tick_count % 10_000_000 == 0 {
            println!("{}", self.cpu);
            println!("End of tick clock {}", self.tick_count);
        }*/

        debug!("End of tick clock {}", self.tick_count);
        trace!("=========================================================");
        /*if self.cpu.pc == 0x020F {
            println!("ERROR");
            println!("{}", self.cpu);
            println!("End of tick clock {}", self.tick_count);
            panic!();
        }*/
        // update tick accordingly
        //self.tick_count += op_result.incr_cycle as u64;
        self.tick_count += 4;
        Ok(())
    }

    pub fn tick_mpsc(&mut self, tx: &SyncSender<GameBoyState>, rx: &Receiver<(u16, u64)>) -> Result<(), InterruptSignal> {
        let (add_addr_watched, mut skip_ticks) = rx.recv().unwrap();

        if skip_ticks == 0 {skip_ticks = 1;} // clamp to avoid panic on the following line
        for _ in 0..skip_ticks-1 {
            debug!("Tick clock {}", self.tick_count);
            self.cpu.do_work()?;
            self.ppu.do_work()?;
            self.timers.do_work()?;
            self.timers.do_work()?;
            self.ppu.do_work()?;
            self.timers.do_work()?;
            self.timers.do_work()?;

            debug!("End of tick clock {}", self.tick_count);
            trace!("=========================================================");
            self.tick_count += 4;  
        }


        debug!("Tick clock {}", self.tick_count);
        self.cpu.do_work()?;
        self.ppu.do_work()?;
        self.timers.do_work()?;
        self.timers.do_work()?;
        self.ppu.do_work()?;
        self.timers.do_work()?;
        self.timers.do_work()?;
        let cpu_state = CPUState::from_cpu(&self.cpu, add_addr_watched);
        let vram_state = VRamState::from_bus(&self.cpu.bus.borrow());
        let ppu_state = PPUState::from_ppu(&self.ppu);
        // TODO cannot send entire screen through mpsc, crashes if not in --release mode
        let gameboy_state = GameBoyState::new(cpu_state, vram_state, ppu_state, Box::new(self.ppu.screen));
        tx.send(gameboy_state);

        debug!("End of tick clock {}", self.tick_count);
        trace!("=========================================================");
        self.tick_count += 4;  
        Ok(())
    }

    fn _print_interrupt_log(&self, interrupt: InterruptSignal) {
        error!("Triggered interrupt: {}", interrupt);
        error!("Tick count: {}", self.tick_count);
        error!("CPU: {}", self.cpu);
    }
}

fn pause() {
    let mut stdout = stdout();
    //stdout.write(b"Press Enter to continue...").unwrap();
    stdout.flush().unwrap();
    stdin().read(&mut [0, 0]).unwrap();
}
