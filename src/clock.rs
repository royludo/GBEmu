use std::{io::{stdin, stdout, Read, Write}, sync::mpsc::{Receiver, SyncSender}, thread, time};

use log::{debug, error, trace};

use crate::cpu::{CPUState, CPU};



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
    pub cpu: &'a mut CPU<'a>

}

impl<'a> Clock<'a> {
    pub fn new(mode: ClockMode, cpu: &'a mut CPU<'a>) -> Self {
        return Clock{tick_count: 0, mode, cpu: cpu};
    }

    pub fn start(&mut self, tx: Option<SyncSender<CPUState>>, rx: Option<Receiver<u16>>) {
        match self.mode {
            ClockMode::Step => {
                loop {
                    self.tick();
                    pause();
                }
            },
            ClockMode::Stop_at(tick_number) => {
                while self.tick_count < tick_number {
                    self.tick();
                }
            },
            ClockMode::Goto_tick_then_Step(tick_number) => {
                while self.tick_count < tick_number {
                    self.tick();
                }
                loop {
                    self.tick();
                    pause();
                }
            },
            ClockMode::Continuous(tick_per_second) => {
                let time_interval = time::Duration::from_secs_f64(1.0 / tick_per_second as f64);
                loop {
                    self.tick();
                    thread::sleep(time_interval)
                }
            },
            ClockMode::Unlimited => {
                loop {
                    self.tick();
                }
            }
            ClockMode::MessagePassingStep => {
                let tx = tx.unwrap();
                let rx = rx.unwrap();
                loop {
                    self.tick_mpsc(&tx, &rx);
                    //pause();
                }
            },
            ClockMode::Goto_tick_then_MsgPassStep(tick_number) => {
                while self.tick_count < tick_number {
                    self.tick();
                }
                
                let tx = tx.unwrap();
                let rx = rx.unwrap();
                loop {
                    self.tick_mpsc(&tx, &rx);
                    //pause();
                }
            },
            ClockMode::Break_on_PCaddr_then_MsgPassStep(addr) => {
                while self.cpu.pc != addr {
                    self.tick();
                }
                
                let tx = tx.unwrap();
                let rx = rx.unwrap();
                loop {
                    self.tick_mpsc(&tx, &rx);
                    //pause();
                }
            },
            
            
        }
    }

    pub fn tick(&mut self) {
        debug!("Tick clock {}", self.tick_count);
        //self.cpu.tick();
        //let op_result = self.cpu.do_work();
        self.cpu.do_work();

        // update cpu state accordingly
        /*self.cpu.pc += op_result.incr_pc as u16;
        for op in op_result.queue_micro_op {
            self.cpu.micro_op_queue.push_back(op);
        }*/

        let sc = self.cpu.bus.mem_read(0xFF02);
        if sc == 0x81 {
            let sb = self.cpu.bus.mem_read(0xFF01);
            print!("{}", sb as char);
            self.cpu.bus.mem_write(0xFF02, 0x00);
        }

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
    }

    pub fn tick_mpsc(&mut self, tx: &SyncSender<CPUState>, rx: &Receiver<u16>) {
        let add_addr_watched= rx.recv().unwrap();
        debug!("Tick clock {}", self.tick_count);
        self.cpu.do_work();
        let cpu_state = CPUState::from_cpu(&self.cpu, add_addr_watched);
        tx.send(cpu_state);

        debug!("End of tick clock {}", self.tick_count);
        trace!("=========================================================");
        self.tick_count += 4;  
    }
}

fn pause() {
    let mut stdout = stdout();
    //stdout.write(b"Press Enter to continue...").unwrap();
    stdout.flush().unwrap();
    stdin().read(&mut [0, 0]).unwrap();
}
