use std::{cell::RefCell, collections::VecDeque, fmt::Display, rc::Rc, u16};

use bitfield_struct::bitfield;
use log::{debug, error, trace};
use crate::{bus::{self, Bus, GBInterrupt, IF_a}, cpu_arithmetic::*, errors::InterruptSignal};
use opcode_parser::{Opcode, OpcodeFile};

/*
    the number between 0-7 corresponding to the registers or [hl]
        0	1	2	3	4	5	6	    7
    r8	b	c	d	e	h	l	[hl]    a
*/
#[derive(Debug, Clone, Copy)]
pub struct R8(u8);
impl R8 {
    pub fn from_mask(val: u8, mask: u8) -> Self {
        return R8((val & mask) >> mask.trailing_zeros());
    }
}

#[derive(Debug, Clone, Copy)]
pub struct R16(u8);

#[derive(Debug, Clone, Copy)]
pub struct Cond(u8);
impl Cond {
    pub fn from_mask(val: u8, mask: u8) -> Self {
        return Cond((val & mask) >> mask.trailing_zeros());
    }
}

#[bitfield(u8)]
pub struct Freg {
    #[bits(4)]
    pub other: u8,
    pub c: bool,
    pub h: bool,
    pub n: bool,
    pub z: bool,
}

impl Display for Freg {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "0b{}{}{}{}{:04b}", 
            self.z() as u8, 
            self.n() as u8, 
            self.h() as u8, 
            self.c() as u8, 
            self.other() as u8, 
        )
    }
}


#[derive(Debug)]
pub enum JumpType {
    Relative8bit,
    Direct16bit,
}

#[derive(Debug)]
pub enum MicroOp {
    /*WriteLater(u16, u8),
    ReadLater(u16),
    InstantWrite,
    InstantRead(u8),*/

    ClearInternalBuffer,

    ReadFromHLPointerIntoR8(R8),
    WriteToHLPointerFromR8(R8),
    ReadByteIntoNonHLR8(u8),
    BufferCurrentByte,
    WriteBufferToHLPointer,
    //AddHLPointerToA,
    ReadFromHLPointerAndDoSomething(fn(&mut CPU, u8)),
    ReadNextByteAndDoSomething(fn(&mut CPU, u8)),

    ReadFromHLPointerAndDoSomethingIntoBuffer(fn(&mut CPU, u8) -> u8),

    ReadFromHLPointerAndDoBitOps(fn(&mut CPU, u8, u8), u8),

    ReadFromHLPointerAndDoBitOpsIntoBuffer(fn(&mut CPU, u8, u8) -> u8, u8),

    //BufferCurrentByteAndIncrPC,
    WriteBufferToR16(R16),
    WriteRegAToR16Pointer(R16),
    WriteR16PointerToRegA(R16),

    // u8 is 0 or 1, which 8-bit part of SP to write, low or high
    WriteSPByteToBufferAsAddr(u8),

    JumpAtBuffered8bitOffset,
    EvaluateConditionAndMakeJumpType(Cond, JumpType),
    JumpAtBuffered16bitAddr,

    DecSP,
    IncSP,
    CopyR8toSPAddr(R8),
    CopySPAddrToR8(R8),
    CopyRegFtoSPAddr,
    CopySPAddrToRegF,

    // u8 is 0 or 1, which 8-bit part of 16 bit to write, low or high
    CopyCurrentPCAddrPartToSPAddr(u8),
    EvaluateConditionAndMakeCall(Cond),
    // u8 is 0 or 1, which 8-bit part of 16 bit to write, low or high
    CopySPAddrToBuffer16BytePart,
    EvaluateConditionAndMakeReturn(Cond),

    WriteAToCptrHi,
    WriteCptrHiToA,
    WriteAToBufferAsPtrHi,
    WriteBufferAsPtrHiToA,

    WriteBuffer16PtrToA,
    WriteAtoBuffer16Ptr,

    CopyHLtoSP,
    AddBufferAsE8toSP,
    CopyBufferAsE8PlusSPtoHL,

    TickClock,
    IncrPC,
    Itik, // = IncrPC and then TickClock
}

#[derive(Debug)]
pub enum MicroOpR8Read {
    InstantRead(u8),
    ReadFromHL,
}

#[derive(Debug)]
pub enum MicroOpR8Write {
    InstantWrite,
    WriteToHL
}

#[derive(Debug, Clone)]
pub enum CurrentInstruction {
    Unprefixed(u8),
    CBPrefixed(u8)
}
impl Default for CurrentInstruction {
    fn default() -> Self {
        Self::Unprefixed(0)
    }
}

#[derive(Debug)]
pub struct OpResult {
    pub incr_pc: u8,
    pub queue_micro_op: Vec<MicroOp>,
    pub incr_cycle: u8,
}
impl Default for OpResult {
    fn default() -> Self {
        Self { incr_pc: 1, queue_micro_op: vec![], incr_cycle: 4 }
    }
}


#[derive(Debug)]
pub struct CPU<'a> {
    pub a: u8,
    pub f: Freg,
    pub b: u8,
    pub c: u8,
    pub d: u8,
    pub e: u8,
    pub h: u8,
    pub l: u8,

    pub sp: u16,
    pub pc: u16,

    pub ime: bool,

    pub bus: &'a Rc<RefCell<Bus>>,
    pub opcodes: &'a OpcodeFile,

    // cpu only acts when it is 0
    // represents the duration of operations cycles in the real hardware
    // set at first and then constantly decrements
    //pub wait_tick_count: u8,

    // when true, signals that cpu should fetch instr infos on this cycle
    // when false, cpu will wait for wait_tick_count before executing instr
    //pub fetch_instr_flag: bool,

    pub micro_op_queue: VecDeque<MicroOp>,

    pub current_instr: CurrentInstruction,
    pub instr_additional_bytes: Vec<u8>,

    // flag used when the prefix byte is encoutered to signal that next byte is a CB instruction
    // this flag shouldn't be used any further, current_instr should be used for prefix/non-prefix information
    pub current_is_cb_prefixed: bool,

    // flag used with EI that takes effect only after the following instruction
    pub ei_after_next_instr: bool,

    pub is_halted: bool,
    // this flag remembers if halt was triggered with interrupt pending, creating halt bug
    // TODO maybe implement halt bug behavior
    pub trigger_halt_bug: bool,
}

impl<'a> Display for CPU<'a> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, 
            "\n| a: {:#04X} f: {}\t\tb: {:#04X} c: {:#04X}\t\td: {:#04X} e: {:#04X}\t\th: {:#04X} l: {:#04X}
| sp: {:#06X} pc: {:#06X}
| internal buffer: {:?}
| mem@0x0100: {}"
        , self.a, self.f, self.b, self.c, self.d, self.e, self.h, self.l,
        self.sp, self.pc, 
        self.instr_additional_bytes,
        self.bus.borrow().memory[0x0100..0x0110].iter().map(|e| format!("{:#04X}", e)).collect::<Vec<String>>().join(" "))
    }
}

impl<'a> CPU<'a> {
    pub fn new(bus: &'a Rc<RefCell<Bus>>, opcode_file: &'a OpcodeFile) -> Self {
        let mut cpu = CPU {
            a: 0x01, f: Freg::from_bits(0x00), // F has to be overwritten during boot
            b: 0x00, c: 0x13,
            d: 0, e: 0xD8,
            h: 0x01, l: 0x4D,
            sp: 0xFFFE,
            pc: 0x0100,
            ime: false,
            bus,
            opcodes: opcode_file,
            //wait_tick_count: 0,
            //fetch_instr_flag: true,
            micro_op_queue: VecDeque::new(),
            current_instr: CurrentInstruction::Unprefixed(0x00),
            instr_additional_bytes: vec![],
            current_is_cb_prefixed: false,
            ei_after_next_instr: false,
            is_halted: false,
            trigger_halt_bug: false,
        };

        // BOOT
        // see https://gbdev.io/pandocs/Power_Up_Sequence.html#cpu-registers
        trace!("Start CPU BOOT");
        let header_checksum = cpu.bus.borrow().mem_read(0x014D).unwrap();
        cpu.f.set_z(true);
        cpu.f.set_n(false);
        if header_checksum == 0 {
            cpu.f.set_h(false);
            cpu.f.set_c(false);
        }
        else {
            cpu.f.set_h(true);
            cpu.f.set_c(true);
        }
        trace!("End CPU BOOT");

        return cpu;
    }

    pub fn read_af(&self) -> u16 {
        return ((self.a as u16) << 8) + self.f.into_bits() as u16;
    }

    pub fn read_bc(&self) -> u16 {
        return ((self.b as u16) << 8) + self.c as u16;
    }

    pub fn read_de(&self) -> u16 {
        return ((self.d as u16) << 8) + self.e as u16;
    }

    pub fn read_hl(&self) -> u16 {
        return ((self.h as u16) << 8) + self.l as u16;
    }

    pub fn write_bc(&mut self, val: u16) {
        self.b = ((val & 0xFF00) >> 8) as u8;
        self.c = (val & 0x00FF) as u8;
    }

    pub fn write_de(&mut self, val: u16) {
        self.d = ((val & 0xFF00) >> 8) as u8;
        self.e = (val & 0x00FF) as u8;
    }

    pub fn write_hl(&mut self, val: u16) {
        self.h = ((val & 0xFF00) >> 8) as u8;
        self.l = (val & 0x00FF) as u8;
    }

    /*
        rework clock ticking
        let cpu run micro operations in succession
        cpu says how much cycle in spent, returns it
        then give thoses cycles to other components to run

        read opcode 4 cycles
        read additional +4
        read again addtional byte +4
        write result +4
        ...

        each time, return cycle spent so PPU can update as much as necessary

        on 1st opcode read, queue micro operations to execute after

        let emulation run a fast as possible then sleep for 1/60s (= 1 frame)
     */
    pub fn do_work(&mut self) -> Result<(), InterruptSignal> {
        trace!("----- CPU -----");
        if self.micro_op_queue.is_empty() {
            // previous instruction has been entirely carried out, resolve EI
            if self.ei_after_next_instr {
                // should this be at the end of the function so it happens at the end of the current cycle ?
                trace!("Set IME");
                self.ime = true;
                self.ei_after_next_instr = false;
            }

            // interrupt check should be done here, happen in parallel to fetch
            // then do equivalent to RST -> interrupt handler address
            // see https://www.reddit.com/r/EmuDev/comments/1eklgl3/comment/lgm925x
            // in fact, here the cpu has to choose between normal instruction processing
            // or interrupt handling
            trace!("Check for pending interrupts");
            let and_result = self.bus.borrow().mem_read(bus::IE_a)? & self.bus.borrow().mem_read(bus::IF_a)?;
            if and_result > 0 {
                trace!("Interrupt is pending");
                if self.ime {
                    trace!("Interrupt should be handled");
                    
                    // interrupt needs to be handled in order of priority (lo bit to hi)
                    let int_type = if and_result & 0b0000_0001 > 0 {
                        GBInterrupt::Vblank
                    }
                    else if and_result & 0b0000_0010 > 0 {
                        GBInterrupt::Stat
                    }
                    else if and_result & 0b0000_0100 > 0 {
                        GBInterrupt::Timer
                    }
                    else if and_result & 0b0000_1000 > 0 {
                        GBInterrupt::Serial
                    }
                    else if and_result & 0b0001_0000 > 0 {
                        GBInterrupt::Joypad
                    }
                    else {
                        panic!("IF & IE produced unexpected value: {}", and_result);
                    };
                    let micro_ops = self.handle_interrupt(int_type)?;
                    debug!("MicroOps: {:?}", micro_ops);
                    assert!(micro_ops.len() > 0, "MicroOp vec cannot be empty, should at least contain TickClock micro instruction");
                    for op in micro_ops {
                        self.micro_op_queue.push_back(op);
                    }
                    self.resolve_micro_op_queue()?;

                    // wake up from halt after handling interrupt
                    self.is_halted = false;

                    debug!("{}", self);
                    return Ok(());
                }

                // halt was executed without IME set, wake up from halt without handling interrupt
                self.is_halted = false;
            }

            // while in halt mode do nothing
            // if coming out of halt, then flag is reset at this point
            if self.is_halted {
                trace!("Is halt");
                return Ok(());
            }

            trace!("Fetch instructions infos");
            let instr = self.bus.borrow().mem_read(self.pc)?;

            if instr == 0xCB && !self.current_is_cb_prefixed {
                // PREFIX
                // signal that it is prefix and return early
                //println!("{}", self.single_line_display());
                self.current_is_cb_prefixed = true;
                self.pc += 1;
                return Ok(());
            }
            else {
                if self.current_is_cb_prefixed {
                    self.current_instr = CurrentInstruction::CBPrefixed(instr);
                    self.current_is_cb_prefixed = false;
                }
                else {  
                    //println!("{}", self.single_line_display());
                    self.current_instr = CurrentInstruction::Unprefixed(instr);
                }
            }

            // normal processing of instruction
            
            let opcode_info = match self.current_instr {
                CurrentInstruction::Unprefixed(instr) => self.opcodes.get_unprefixed(instr),
                CurrentInstruction::CBPrefixed(instr) => self.opcodes.get_cbprefixed(instr),
            };
            debug!("Opcode info: {}", opcode_info);

            let micro_ops  = match self.current_instr {
                CurrentInstruction::Unprefixed(instr) => self.process_unprefixed_instr(instr, &opcode_info),
                CurrentInstruction::CBPrefixed(instr) => self.process_cbprefixed_instr(instr, &opcode_info),
            };
            debug!("MicroOps: {:?}", micro_ops);
            assert!(micro_ops.len() > 0, "MicroOp vec cannot be empty, should at least contain TickClock micro instruction");
            for op in micro_ops {
                self.micro_op_queue.push_back(op);
            }

            /*let mut op_result = OpResult{ incr_pc: 0, queue_micro_op: vec![], incr_cycle: 4};
            if let Some(ops) = micro_ops {
                for op in ops {
                    op_result.queue_micro_op.push(op);
                    //self.micro_op_queue.push_back(op);
                }
                // sometimes we need to increment pc here, sometimes not
                // example: when imm8 needed, need to increment
                // when LD to or from [HL], signle instruction, no increment of pc, but still need additional micro op
            }
            else {
                op_result.incr_pc = 1;
            }*/

            //debug!("Micro op queue: {:?}", self.micro_op_queue);
            //debug!("OP result: {:?}", op_result);
            self.resolve_micro_op_queue()?;
            debug!("{}", self);
            return Ok(());
        }
        else {
            /*trace!("Process next micro-op");

            let micro_op = self.micro_op_queue.pop_front().unwrap();
            debug!("Perform micro-op {:?}", micro_op);

            let op_result = self.resolve_micro_op(micro_op);
            debug!("Op result: {:?}", op_result);
            debug!("{}", self);

            return op_result;*/
            self.resolve_micro_op_queue()?;
            debug!("{}", self);
            return Ok(());
        }
    }

    pub fn resolve_micro_op_queue(&mut self) -> Result<(), InterruptSignal>{
        trace!("Resolve micro-op queue");
        while let Some(micro_op) = self.micro_op_queue.pop_front()  {
            trace!("Tick clock or micro-op: {:?}", micro_op);
            match micro_op {
                MicroOp::TickClock => return Ok(()),
                MicroOp::Itik => {
                    self.pc += 1;
                    return Ok(());
                },
                m => self.resolve_micro_op(m)?,
            }
        }
        Ok(())
    }

    pub fn process_unprefixed_instr(&mut self, instr: u8, opcode_info: &Opcode) -> Vec<MicroOp> {
        trace!("Process opcode: {:#04X} {:#010b}", instr, instr);
        //debug!("test 0x{:02X?} {}", instr & 0b1100_0000, instr & 0b1100_0000);

        if instr == 0x00 {
            trace!("NOP");
            return vec![MicroOp::Itik];
        }
        else if instr & 0b1100_0000 == 0x00 { // block 0

            if instr & 0b1100_1111 == 1 {
                trace!("LD r16, imm16");
                let dest_reg = (instr & 0b0011_0000) >> 4;
                return vec![
                    MicroOp::Itik,
                    MicroOp::BufferCurrentByte,
                    MicroOp::Itik,
                    MicroOp::BufferCurrentByte,
                    MicroOp::WriteBufferToR16(R16(dest_reg)),
                    MicroOp::Itik,
                ];
            }   
            else if instr & 0b1100_1111 == 2 {
                trace!("LD [r16], a");
                let dest_reg = (instr & 0b0011_0000) >> 4;
                return vec![
                    MicroOp::TickClock,
                    MicroOp::WriteRegAToR16Pointer(R16(dest_reg)),
                    MicroOp::Itik,
                ];
            }
            else if instr & 0b1100_1111 == 0b0000_1010 {
                trace!("LD a, [r16]");
                let dest_reg = (instr & 0b0011_0000) >> 4;
                return vec![
                    MicroOp::TickClock,
                    MicroOp::WriteR16PointerToRegA(R16(dest_reg)),
                    MicroOp::Itik,
                ];
            }
            else if instr == 0b0000_1000 {
                trace!("LD [imm16], sp");
                return vec![
                    MicroOp::Itik,
                    MicroOp::BufferCurrentByte,
                    MicroOp::Itik,
                    MicroOp::BufferCurrentByte,
                    MicroOp::TickClock,
                    MicroOp::WriteSPByteToBufferAsAddr(0),
                    MicroOp::TickClock,
                    MicroOp::WriteSPByteToBufferAsAddr(1),
                    MicroOp::ClearInternalBuffer,
                    MicroOp::Itik,
                ];
            }
            else if instr & 0b1100_1111 == 3 {
                trace!("INC r16");
                let reg = R16((instr & 0b0011_0000) >> 4);
                let val = self.read_from_r16(reg);
                let (result, _) = val.overflowing_add(1);
                self.store_16_bit_to_buffer(result);
                return vec![
                   MicroOp::TickClock,
                   MicroOp::WriteBufferToR16(reg),
                   MicroOp::Itik
                ];
            }
            else if instr & 0b1100_1111 == 0b0000_1011 {
                trace!("DEC r16");
                let reg = R16((instr & 0b0011_0000) >> 4);
                let val = self.read_from_r16(reg);
                let (result, _) = val.overflowing_sub(1);
                self.store_16_bit_to_buffer(result);
                return vec![
                   MicroOp::TickClock,
                   MicroOp::WriteBufferToR16(reg),
                   MicroOp::Itik
                ];
            }
            else if instr & 0b1100_1111 == 0b0000_1001 {
                trace!("ADD hl, r16");
                let reg = R16((instr & 0b0011_0000) >> 4);
                let val = self.read_from_r16(reg);
                let result = perform_ADD_to_HL_16(self, val);
                self.store_16_bit_to_buffer(result);
                return vec![
                   MicroOp::TickClock,
                   MicroOp::WriteBufferToR16(R16(2)),
                   MicroOp::Itik
                ];
            }
            
            // opcodes of the form 0x[0..=3]6 or 0x[0..=3]E
            else if (instr & 0b1111_0000) >> 4 < 4 && (instr & 0b0000_1111 == 0x06 || instr & 0b0000_1111 == 0x0E) {
                trace!("LD imm8");
                let dest_reg = (instr & 0b0011_1000) >> 3;
                trace!("Into: {:#04X}", dest_reg);
                if dest_reg == 6 { // HL
                    return vec![
                        MicroOp::Itik,
                        MicroOp::BufferCurrentByte,
                        MicroOp::TickClock,
                        MicroOp::WriteBufferToHLPointer,
                        MicroOp::Itik,
                    ];
                }
                else {
                    return vec![
                        MicroOp::Itik,
                        MicroOp::ReadByteIntoNonHLR8(dest_reg),
                        MicroOp::Itik,
                    ];
                }
            }
            else if instr & 0b0000_0111 == 0x04 {
                trace!("INC r8");
                let reg = R8::from_mask(instr, 0b0011_1000);
                return self.unary_operation_on_r8(reg, perform_INC_on_val);

            }
            else if instr & 0b0000_0111 == 0x05 {
                trace!("DEC r8");
                let reg = R8::from_mask(instr, 0b0011_1000);
                return self.unary_operation_on_r8(reg, perform_DEC_on_val);
            }
            else if instr == 0b0000_0111 {
                trace!("RLCA");
                let result = perform_RLC_on_val(self, self.a);
                self.f.set_z(false);
                self.a = result;
                return vec![MicroOp::Itik];
            }
            else if instr == 0b0000_1111 {
                trace!("RRCA");
                let result = perform_RRC_on_val(self, self.a);
                self.f.set_z(false);
                self.a = result;
                return vec![MicroOp::Itik];
            }
            else if instr == 0b0001_0111 {
                trace!("RLA");
                let result = perform_RL_on_val(self, self.a);
                self.f.set_z(false);
                self.a = result;
                return vec![MicroOp::Itik];
            }
            else if instr == 0b0001_1111 {
                trace!("RRA");
                let result = perform_RR_on_val(self, self.a);
                self.f.set_z(false);
                self.a = result;
                return vec![MicroOp::Itik];
            }
            else if instr == 0b0010_0111 {
                trace!("DAA");

                // see https://blog.ollien.com/posts/gb-daa/
                let mut adjust = 0_u8;
	            let mut should_carry = false;

                if (!self.f.n() && self.a & 0xF > 0x09) || self.f.h() {
                    adjust += 0x06;
                }
                if (!self.f.n() && self.a > 0x99) || self.f.c() {
                    adjust += 0x60;
                    should_carry = true;
                }
                let result = if !self.f.n() {
                    self.a.wrapping_add(adjust)
                } else {
                    self.a.wrapping_sub(adjust)
                };
                self.f.set_z(result == 0);
                self.f.set_h(false);
                self.f.set_c(should_carry);
                self.a = result;
                return vec![MicroOp::Itik];
            }
            else if instr == 0b0010_1111 {
                trace!("CPL");
                self.a = !self.a;
                self.f.set_n(true);
                self.f.set_h(true);
                return vec![MicroOp::Itik];
            }
            else if instr == 0b0011_0111 {
                trace!("SCF");
                self.f.set_n(false);
                self.f.set_h(false);
                self.f.set_c(true);
                return vec![MicroOp::Itik];
            }
            else if instr == 0b0011_1111 {
                trace!("CCF");
                let carry_flag = self.f.c();
                self.f.set_n(false);
                self.f.set_h(false);
                self.f.set_c(!carry_flag);
                return vec![MicroOp::Itik];
            }
            else if instr == 0b0001_1000 {
                trace!("JR imm8");
                return vec![
                    MicroOp::Itik,
                    MicroOp::BufferCurrentByte,
                    MicroOp::TickClock,
                    MicroOp::JumpAtBuffered8bitOffset,
                    MicroOp::ClearInternalBuffer,
                    MicroOp::TickClock, // jump means no need to change PC
                    ];
            }
            else if instr & 0b1110_0111 == 0x20 {
                trace!("JR cond, imm8");
                let condition = Cond::from_mask(instr, 0b0001_1000);
                return vec![
                    MicroOp::Itik,
                    MicroOp::BufferCurrentByte,
                    // this micro-op will add more to the queue depending on condition evaluation
                    MicroOp::EvaluateConditionAndMakeJumpType(condition, JumpType::Relative8bit),
                ];
            }
            else if instr == 0b0001_0000 {
                error!("STOP");
                // TODO
                return vec![MicroOp::Itik];
            }
            else {
                panic!("An opcode was not managed, should not happen here");
            }
        }
        else if instr & 0b1100_0000 == 0x40 { // block 1
            trace!("LD block");
            if instr == 0x76 {
                // special case, LD [hl] [hl] gives HALT
                self.is_halted = true;

                // check if an interrupt is pending and IME not set when halting, as it triggers the halt bug
                let and_result = self.bus.borrow().memory[bus::IE_a as usize] & self.bus.borrow().memory[bus::IF_a as usize];
                self.trigger_halt_bug = and_result > 0 && !self.ime;
                
                return vec![MicroOp::Itik];
            }
            else {
                let dest = R8::from_mask(instr, 0b0011_1000); // (instr & 0b0011_1000) >> 3;
                let src = R8::from_mask(instr, 0b0000_0111); // instr & 0b0000_0111;
                trace!("From: {:#04X} to {:#04X}", src.0, dest.0);
                // [hl] not instant, need 1 more cycle
                let micro_op1 = self.read_from_r8(src);
                match micro_op1 {
                    MicroOpR8Read::InstantRead(val) => {
                        let micro_op2 = self.write_to_r8(dest, val);
                        return match micro_op2 {
                            MicroOpR8Write::InstantWrite => vec![MicroOp::Itik], //OpResult::default(),
                            MicroOpR8Write::WriteToHL => 
                                vec![
                                    MicroOp::TickClock,
                                    MicroOp::WriteToHLPointerFromR8(src),
                                    MicroOp::Itik
                                ],
                        }
                    },
                    MicroOpR8Read::ReadFromHL => {
                        // if we have [hl] as source it's guaranteed to have a normal reg as dest,
                        // else its [hl] [hl] which is the special case HALT
                        return vec![
                            MicroOp::TickClock,
                            MicroOp::ReadFromHLPointerIntoR8(dest),
                            MicroOp::Itik
                        ];
                    },
                }
            }
        }
        else if instr & 0b1100_0000 == 0x80 { // block 2
            trace!("8-bit arithmetic block");
            if ((instr & 0b1111_1000) >> 3) == 0x10 {
                trace!("ADD r8");
                let reg = R8::from_mask(instr, 0b0000_0111);
                return self.read_r8_and_do_something(reg, perform_ADD_to_A);
            }
            else if ((instr & 0b1111_1000) >> 3) == 0x11 {
                trace!("ADC r8");
                let reg = R8::from_mask(instr, 0b0000_0111);
                return self.read_r8_and_do_something(reg, perform_ADC_to_A);
            }
            else if ((instr & 0b1111_1000) >> 3) == 0x12 {
                trace!("SUB r8");
                let reg = R8::from_mask(instr, 0b0000_0111);
                return self.read_r8_and_do_something(reg, perform_SUB_from_A);
            }
            else if ((instr & 0b1111_1000) >> 3) == 0x13 {
                trace!("SBC r8");
                let reg = R8::from_mask(instr, 0b0000_0111);
                return self.read_r8_and_do_something(reg, perform_SBC_from_A);
            }
            else if ((instr & 0b1111_1000) >> 3) == 0x14 {
                trace!("AND r8");
                let reg = R8::from_mask(instr, 0b0000_0111);
                return self.read_r8_and_do_something(reg, perform_AND_to_A);
            }
            else if ((instr & 0b1111_1000) >> 3) == 0x15 {
                trace!("XOR r8");
                let reg = R8::from_mask(instr, 0b0000_0111);
                return self.read_r8_and_do_something(reg, perform_XOR_to_A);
            }
            else if ((instr & 0b1111_1000) >> 3) == 0x16 {
                trace!("OR r8");
                let reg = R8::from_mask(instr, 0b0000_0111);
                return self.read_r8_and_do_something(reg, perform_OR_to_A);
            }
            else if ((instr & 0b1111_1000) >> 3) == 0x17 {
                trace!("CP r8");
                let reg = R8::from_mask(instr, 0b0000_0111);
                return self.read_r8_and_do_something(reg, perform_CP_to_A);
            }
            else {
                panic!("An opcode was not managed, should not happen here");
            }
        }
        else if instr & 0b1100_0000 == 0xC0 { // block 3
            // imm8 arithmetic
            if instr == 0xC6 {
                trace!("ADD imm8");
                return vec![MicroOp::Itik, MicroOp::ReadNextByteAndDoSomething(perform_ADD_to_A), MicroOp::Itik];
            }
            else if instr == 0xCE {
                trace!("ADC imm8");
                return vec![MicroOp::Itik, MicroOp::ReadNextByteAndDoSomething(perform_ADC_to_A), MicroOp::Itik];
            }
            else if instr == 0xD6 {
                trace!("SUB imm8");
                return vec![MicroOp::Itik, MicroOp::ReadNextByteAndDoSomething(perform_SUB_from_A), MicroOp::Itik];
            }
            else if instr == 0xDE {
                trace!("SBC imm8");
                return vec![MicroOp::Itik, MicroOp::ReadNextByteAndDoSomething(perform_SBC_from_A), MicroOp::Itik];
            }
            else if instr == 0xE6 {
                trace!("AND imm8");
                return vec![MicroOp::Itik, MicroOp::ReadNextByteAndDoSomething(perform_AND_to_A), MicroOp::Itik];
            }
            else if instr == 0xEE {
                trace!("XOR imm8");
                return vec![MicroOp::Itik, MicroOp::ReadNextByteAndDoSomething(perform_XOR_to_A), MicroOp::Itik];
            }
            else if instr == 0xF6 {
                trace!("OR imm8");
                return vec![MicroOp::Itik, MicroOp::ReadNextByteAndDoSomething(perform_OR_to_A), MicroOp::Itik];
            }
            else if instr == 0xFE {
                trace!("CP imm8");
                return vec![MicroOp::Itik, MicroOp::ReadNextByteAndDoSomething(perform_CP_to_A), MicroOp::Itik];
            }
            else if (instr & 0b1110_0111) == 0xC0 {
                trace!("RET cc");
                let condition = Cond::from_mask(instr, 0b0001_1000);
                return vec![
                    MicroOp::TickClock,
                    // this micro-op will add more to the queue depending on condition evaluation
                    MicroOp::EvaluateConditionAndMakeReturn(condition),
                ];
            }
            else if instr == 0xC9 {
                trace!("RET");
                return vec![
                    MicroOp::TickClock,
                    MicroOp::CopySPAddrToBuffer16BytePart,
                    MicroOp::IncSP,
                    MicroOp::TickClock,
                    MicroOp::CopySPAddrToBuffer16BytePart,
                    MicroOp::IncSP,
                    MicroOp::TickClock,
                    MicroOp::JumpAtBuffered16bitAddr,
                    MicroOp::ClearInternalBuffer,
                    MicroOp::TickClock,
                ];
            }
            else if instr == 0xD9 {
                trace!("RETI"); // = EI then RET
                self.ei_after_next_instr = true;
                return vec![
                    MicroOp::TickClock,
                    MicroOp::CopySPAddrToBuffer16BytePart,
                    MicroOp::IncSP,
                    MicroOp::TickClock,
                    MicroOp::CopySPAddrToBuffer16BytePart,
                    MicroOp::IncSP,
                    MicroOp::TickClock,
                    MicroOp::JumpAtBuffered16bitAddr,
                    MicroOp::ClearInternalBuffer,
                    MicroOp::TickClock,
                ];
            }
            else if (instr & 0b1110_0111) == 0xC2 {
                trace!("JP cc, imm16");
                let condition = Cond::from_mask(instr, 0b0001_1000);
                return vec![
                    MicroOp::Itik,
                    MicroOp::BufferCurrentByte,
                    MicroOp::Itik,
                    MicroOp::BufferCurrentByte,
                    // this micro-op will add more to the queue depending on condition evaluation
                    MicroOp::EvaluateConditionAndMakeJumpType(condition, JumpType::Direct16bit),
                ];
            }
            else if instr == 0xC3 {
                trace!("JP imm16");
                return vec![
                    MicroOp::Itik,
                    MicroOp::BufferCurrentByte,
                    MicroOp::Itik,
                    MicroOp::BufferCurrentByte,
                    MicroOp::TickClock,
                    MicroOp::JumpAtBuffered16bitAddr,
                    MicroOp::ClearInternalBuffer,
                    MicroOp::TickClock, // jump means no need to change PC
                    ];
            }
            else if instr == 0xE9 {
                trace!("JP HL");
                self.pc = self.read_hl();
                return vec![MicroOp::TickClock]; // jump means no need to change PC
            }

            else if (instr & 0b1110_0111) == 0xC4 {
                trace!("Call cond, imm16");
                let condition = Cond::from_mask(instr, 0b0001_1000);
                return vec![
                    MicroOp::Itik,
                    MicroOp::BufferCurrentByte,
                    MicroOp::Itik,
                    MicroOp::BufferCurrentByte,
                    // this micro-op will add more to the queue depending on condition evaluation
                    MicroOp::EvaluateConditionAndMakeCall(condition)
                    ];
            }
            else if instr == 0xCD {
                trace!("Call imm16");
                return vec![
                    MicroOp::Itik,
                    MicroOp::BufferCurrentByte,
                    MicroOp::Itik,
                    MicroOp::BufferCurrentByte,
                    MicroOp::Itik,
                    MicroOp::DecSP,
                    MicroOp::TickClock,
                    MicroOp::CopyCurrentPCAddrPartToSPAddr(1),
                    MicroOp::DecSP,
                    MicroOp::TickClock,
                    MicroOp::CopyCurrentPCAddrPartToSPAddr(0),
                    MicroOp::JumpAtBuffered16bitAddr,
                    MicroOp::ClearInternalBuffer,
                    MicroOp::TickClock]; // jump means no need to change PC
            }
            else if (instr & 0b1100_0111) == 0xC7 {
                trace!("RST vec");
                let addr = ((instr & 0b0011_1000) >> 3) * 8;
                trace!("Call addr: {:#04X}", addr);
                self.instr_additional_bytes.push(addr);
                self.instr_additional_bytes.push(0x00);
                return vec![
                    MicroOp::TickClock,
                    MicroOp::DecSP,
                    MicroOp::TickClock,
                    MicroOp::CopyCurrentPCAddrPartToSPAddr(1),
                    MicroOp::DecSP,
                    MicroOp::TickClock,
                    MicroOp::CopyCurrentPCAddrPartToSPAddr(0),
                    MicroOp::JumpAtBuffered16bitAddr,
                    MicroOp::ClearInternalBuffer,
                    MicroOp::TickClock]; // jump means no need to change PC
            }
            else if (instr & 0b1100_1111) == 0xC1 {
                trace!("POP r16stk");
                let reg = (instr & 0b0011_0000) >> 4;

                 if reg == 3 { // AF special case
                    return vec![
                        MicroOp::TickClock,
                        MicroOp::CopySPAddrToRegF,
                        MicroOp::IncSP,
                        MicroOp::TickClock,
                        MicroOp::CopySPAddrToR8(R8(7)),
                        MicroOp::IncSP,
                        MicroOp::Itik
                    ];
                }
                else {
                    let (reg_hi, reg_lo) = match reg {
                        0 => (R8(0), R8(1)),
                        1 => (R8(2), R8(3)),
                        2 => (R8(4), R8(5)),
                        _ => panic!("reg number too high")
                    };
                    return vec![
                        MicroOp::TickClock,
                        MicroOp::CopySPAddrToR8(reg_lo),
                        MicroOp::IncSP,
                        MicroOp::TickClock,
                        MicroOp::CopySPAddrToR8(reg_hi),
                        MicroOp::IncSP,
                        MicroOp::Itik,
                    ];
                }
            }
            else if (instr & 0b1100_1111) == 0xC5 {
                trace!("PUSH r16stk");
                let reg = (instr & 0b0011_0000) >> 4;
                
                if reg == 3 { // AF special case
                    return vec![
                        MicroOp::TickClock,
                        MicroOp::DecSP,
                        MicroOp::TickClock,
                        MicroOp::CopyR8toSPAddr(R8(7)),
                        MicroOp::DecSP,
                        MicroOp::TickClock,
                        MicroOp::CopyRegFtoSPAddr,
                        MicroOp::Itik
                    ];
                }
                else {
                    let (reg_hi, reg_lo) = match reg {
                        0 => (R8(0), R8(1)),
                        1 => (R8(2), R8(3)),
                        2 => (R8(4), R8(5)),
                        _ => panic!("reg number too high")
                    };
                    return vec![
                        MicroOp::TickClock,
                        MicroOp::DecSP,
                        MicroOp::TickClock,
                        MicroOp::CopyR8toSPAddr(reg_hi),
                        MicroOp::DecSP,
                        MicroOp::TickClock,
                        MicroOp::CopyR8toSPAddr(reg_lo),
                        MicroOp::Itik
                    ];
                }
            }
            else if instr == 0xE2 {
                trace!("LDH [C], A");
                return vec![
                    MicroOp::TickClock,
                    MicroOp::WriteAToCptrHi,
                    MicroOp::Itik,
                ];
            }
            else if instr == 0xE0 {
                trace!("LDH [imm8], A");
                return vec![
                    MicroOp::Itik,
                    MicroOp::BufferCurrentByte,
                    MicroOp::TickClock,
                    MicroOp::WriteAToBufferAsPtrHi,
                    MicroOp::ClearInternalBuffer,
                    MicroOp::Itik,
                ];
            }
            else if instr == 0xEA {
                trace!("LD [imm16], A");
                return vec![
                    MicroOp::Itik,
                    MicroOp::BufferCurrentByte,
                    MicroOp::Itik,
                    MicroOp::BufferCurrentByte,
                    MicroOp::TickClock,
                    MicroOp::WriteAtoBuffer16Ptr,
                    MicroOp::ClearInternalBuffer,
                    MicroOp::Itik,
                ];
            }
            else if instr == 0xF2 {
                trace!("LDH A, [C]");
                return vec![
                    MicroOp::TickClock,
                    MicroOp::WriteCptrHiToA,
                    MicroOp::Itik,
                ];
            }
            else if instr == 0xF0 {
                trace!("LDH A, [imm8]");
                return vec![
                    MicroOp::Itik,
                    MicroOp::BufferCurrentByte,
                    MicroOp::TickClock,
                    MicroOp::WriteBufferAsPtrHiToA,
                    MicroOp::ClearInternalBuffer,
                    MicroOp::Itik,
                ];
            }
            else if instr == 0xFA {
                trace!("LD A, [imm16]");
                return vec![
                    MicroOp::Itik,
                    MicroOp::BufferCurrentByte,
                    MicroOp::Itik,
                    MicroOp::BufferCurrentByte,
                    MicroOp::TickClock,
                    MicroOp::WriteBuffer16PtrToA,
                    MicroOp::ClearInternalBuffer,
                    MicroOp::Itik,
                ];
            }
            else if instr == 0xE8 {
                trace!("ADD SP, e8");
                return vec![
                    MicroOp::Itik,
                    MicroOp::BufferCurrentByte,
                    MicroOp::TickClock,
                    MicroOp::TickClock,
                    MicroOp::AddBufferAsE8toSP,
                    MicroOp::ClearInternalBuffer,
                    MicroOp::Itik,
                ];
            }
            else if instr == 0xF8 {
                trace!("LD HL, SP+e8");
                return vec![
                    MicroOp::Itik,
                    MicroOp::BufferCurrentByte,
                    MicroOp::TickClock,
                    MicroOp::CopyBufferAsE8PlusSPtoHL,
                    MicroOp::ClearInternalBuffer,
                    MicroOp::Itik,
                ];
            }
            else if instr == 0xF9 {
                trace!("LD SP, HL");
                return vec![
                    MicroOp::TickClock,
                    MicroOp::CopyHLtoSP,
                    MicroOp::Itik,
                ];
            }
            else if instr == 0xF3 {
                trace!("DI");
                self.ime = false;
                return vec![MicroOp::Itik];
            }
            else if instr == 0xFB {
                trace!("EI");
                self.ei_after_next_instr = true;
                return vec![MicroOp::Itik];
            }
            else {
                panic!("An opcode was not managed, should not happen here");
            }
        }
        else {
            panic!("An opcode was not managed, should not happen here");
        }

    }

    pub fn process_cbprefixed_instr(&mut self, instr: u8, opcode_info: &Opcode) -> Vec<MicroOp> {
        trace!("Process CB opcode: {:#04X} {:#010b}", instr, instr);

        let first_2_bits = (instr & 0b1100_0000) >> 6;
        if first_2_bits == 0 {
            if ((instr & 0b1111_1000) >> 3) == 0 {
                trace!("RLC r8");
                let reg = R8::from_mask(instr, 0b0000_0111);
                return self.unary_operation_on_r8(reg, perform_RLC_on_val);
            }
            else if ((instr & 0b1111_1000) >> 3) == 1 {
                trace!("RRC r8");
                let reg = R8::from_mask(instr, 0b0000_0111);
                return self.unary_operation_on_r8(reg, perform_RRC_on_val);
            }
            else if ((instr & 0b1111_1000) >> 3) == 2 {
                trace!("RL r8");
                let reg = R8::from_mask(instr, 0b0000_0111);
                return self.unary_operation_on_r8(reg, perform_RL_on_val);
            }
            else if ((instr & 0b1111_1000) >> 3) == 3 {
                trace!("RR r8");
                let reg = R8::from_mask(instr, 0b0000_0111);
                return self.unary_operation_on_r8(reg, perform_RR_on_val);
            }
            else if ((instr & 0b1111_1000) >> 3) == 4 {
                trace!("SLA r8");
                let reg = R8::from_mask(instr, 0b0000_0111);
                return self.unary_operation_on_r8(reg, perform_SLA_on_val);
            }
            else if ((instr & 0b1111_1000) >> 3) == 5 {
                trace!("SRA r8");
                let reg = R8::from_mask(instr, 0b0000_0111);
                return self.unary_operation_on_r8(reg, perform_SRA_on_val);
            }
            else if ((instr & 0b1111_1000) >> 3) == 6 {
                trace!("SWAP r8");
                let reg = R8::from_mask(instr, 0b0000_0111);
                return self.unary_operation_on_r8(reg, perform_SWAP_on_val);
            }
            else if ((instr & 0b1111_1000) >> 3) == 7 {
                trace!("SRL r8");
                let reg = R8::from_mask(instr, 0b0000_0111);
                return self.unary_operation_on_r8(reg, perform_SRL_on_val);
            }
            else {
                panic!("An opcode was not managed, should not happen here");
            }
        }
        else if first_2_bits == 1 {
            trace!("BIT u3 r8");
            let reg = R8::from_mask(instr, 0b0000_0111);
            let bit_index = (instr & 0b0011_1000) >> 3;
            return self.read_r8_and_do_bit_ops_1HL_cycle(reg, bit_index, perform_BIT_on_val);
        }
        else if first_2_bits == 2 {
            trace!("RES u3 r8");
            let reg = R8::from_mask(instr, 0b0000_0111);
            let bit_index = (instr & 0b0011_1000) >> 3;
            return self.read_r8_and_do_bit_ops_2HL_cycle(reg, bit_index, perform_RES_on_val);
        }
        else if first_2_bits == 3 {
            trace!("SET u3 r8");
            let reg = R8::from_mask(instr, 0b0000_0111);
            let bit_index = (instr & 0b0011_1000) >> 3;
            return self.read_r8_and_do_bit_ops_2HL_cycle(reg, bit_index, perform_SET_on_val);
        }
        else {
            panic!("An opcode was not managed, should not happen here");
        }
    }


    pub fn resolve_micro_op(&mut self, micro_op: MicroOp) -> Result<(), InterruptSignal> {
        match micro_op {

            MicroOp::TickClock | MicroOp::Itik => panic!("TickClock or Itik not allowed here, should be resolved up in function chain."),
            MicroOp::IncrPC => {
                self.pc += 1;
                Ok(())
            }
            MicroOp::ClearInternalBuffer => {
                self.instr_additional_bytes.clear();
                Ok(())
            },

            MicroOp::ReadFromHLPointerIntoR8(reg) => {
                let addr = self.read_hl();
                let val = self.bus.borrow().mem_read(addr)?;
                let _ = self.write_to_r8(reg, val); // has to be InstantWrite
                Ok(())
            },
            MicroOp::WriteToHLPointerFromR8(reg) => {
                let addr = self.read_hl();
                let val = match self.read_from_r8(reg) {
                    MicroOpR8Read::InstantRead(v) => v,
                    _ => panic!("Should only be InstantRead"),
                };
                self.bus.borrow_mut().mem_write(addr, val)
            },
            MicroOp::ReadByteIntoNonHLR8(reg) => {
                match reg {
                    0 => self.b = self.bus.borrow().mem_read(self.pc)?,
                    1 => self.c = self.bus.borrow().mem_read(self.pc)?,
                    2 => self.d = self.bus.borrow().mem_read(self.pc)?,
                    3 => self.e = self.bus.borrow().mem_read(self.pc)?,
                    4 => self.h = self.bus.borrow().mem_read(self.pc)?,
                    5 => self.l = self.bus.borrow().mem_read(self.pc)?,
                    7 => self.a = self.bus.borrow().mem_read(self.pc)?,
                    _ => panic!("wrong register number, [HL] not possible here"),
                };
                Ok(())
            },
            MicroOp::BufferCurrentByte => {
                self.instr_additional_bytes.push(self.bus.borrow().mem_read(self.pc)?);
                Ok(())
            },
            /*MicroOp::BufferCurrentByteAndIncrPC => {
                self.instr_additional_bytes.push(self.bus.mem_read(self.pc));
                return OpResult{ incr_pc: 1, queue_micro_op: vec![], incr_cycle: 4};
            },*/
            MicroOp::WriteBufferToHLPointer => {
                let addr = self.read_hl();
                if self.instr_additional_bytes.len() != 1 {
                    panic!("Length of cpu byte buffer is {} and not 1, undefined behavior", self.instr_additional_bytes.len());
                }
                self.bus.borrow_mut().mem_write(addr, self.instr_additional_bytes.pop().unwrap())
            },
            /*MicroOp::AddHLPointerToA => {
                let addr = self.read_hl();
                let val = self.bus.mem_read(addr);

                return self.perform_ADD_to_A(val);
            },*/
            MicroOp::ReadFromHLPointerAndDoSomething(func) => {
                let addr = self.read_hl();
                let val = self.bus.borrow().mem_read(addr)?;
                func(self, val);
                Ok(())
            },
            MicroOp::ReadNextByteAndDoSomething(func) => {
                let val = self.bus.borrow().mem_read(self.pc)?;
                func(self, val);
                Ok(())
            },
            MicroOp::ReadFromHLPointerAndDoSomethingIntoBuffer(func) => {
                let addr = self.read_hl();
                let val = self.bus.borrow().mem_read(addr)?;
                let result_val = func(self, val);
                self.instr_additional_bytes.push(result_val);
                Ok(())
            },
            MicroOp::ReadFromHLPointerAndDoBitOps(func, bit_index) => {
                let addr = self.read_hl();
                let val = self.bus.borrow().mem_read(addr)?;
                func(self, val, bit_index);
                Ok(())
            },
            MicroOp::ReadFromHLPointerAndDoBitOpsIntoBuffer(func, bit_index) => {
                let addr = self.read_hl();
                let val = self.bus.borrow().mem_read(addr)?;
                let result_val = func(self, val, bit_index);
                self.instr_additional_bytes.push(result_val);
                Ok(())
            },
            MicroOp::WriteBufferToR16(r16) => {
                if self.instr_additional_bytes.len() != 2 {
                    panic!("Length of cpu byte buffer is {} and not 2, undefined behavior", self.instr_additional_bytes.len());
                }
                let byte2 = self.instr_additional_bytes.pop().unwrap();
                let byte1 = self.instr_additional_bytes.pop().unwrap();
                let byte16 = ((byte2 as u16) << 8) | byte1 as u16;
                self.write_to_r16(r16, byte16);
                Ok(())
            },
            MicroOp::WriteRegAToR16Pointer(reg) => {
                let addr = self.read_from_r16mem(reg);
                self.bus.borrow_mut().mem_write(addr, self.a)?;
                Ok(())
            },
            MicroOp::WriteR16PointerToRegA(reg) => {
                let addr = self.read_from_r16mem(reg);
                self.a = self.bus.borrow().mem_read(addr)?;
                Ok(())
            },
            MicroOp::WriteSPByteToBufferAsAddr(byte_part) => {
                if self.instr_additional_bytes.len() != 2 {
                    panic!("Length of cpu byte buffer is {} and not 2, undefined behavior", self.instr_additional_bytes.len());
                }
                let mut addr = ((self.instr_additional_bytes[1] as u16) << 8) | self.instr_additional_bytes[0] as u16;
                if byte_part == 1 {
                    addr += 1;
                }
                let byte: u8 = if byte_part == 0 {
                    // low part
                    (self.sp & 0x00FF) as u8 
                } else {
                    // high part
                    (self.sp >> 8) as u8
                };
                self.bus.borrow_mut().mem_write(addr, byte)
            },
            MicroOp::JumpAtBuffered8bitOffset => {
                if self.instr_additional_bytes.len() != 1 {
                    panic!("Length of cpu byte buffer is {} and not 1, undefined behavior", self.instr_additional_bytes.len());
                }
                // casting directly to i16 padds with 0 so we lose the negative
                // going through i8 then i16 padds with 1 correctly
                // important: see this https://www.reddit.com/r/EmuDev/comments/jmo5x1/gameboy_0x20_instruction/
                // offset is computed from the PC of the next instructions, so for me +1
                let offset = self.instr_additional_bytes[0] as i8 as i16 + 1;
                trace!("jump offset {:#04X} {:#010b} {}", offset, offset, offset);
                self.pc = self.pc.checked_add_signed(offset).unwrap();
                Ok(())
            },
            MicroOp::EvaluateConditionAndMakeJumpType(cond, jump_type) => {
                // evaluate
                // if true
                //      tickclock
                //      make jump
                //      clearbuffer
                //      tickclock // only tickclock, no pc+1 as jump was done
                // if false
                //      clearbuffer
                //      itik
                trace!("Microop evaluate before jump with cond: {:?} f: {}", cond, self.f);
                let result = self.evaluate_condition(cond);
                trace!("Condition evaluation result: {}", result);
                if result {
                    self.micro_op_queue.push_back(MicroOp::TickClock);
                    match jump_type {
                        JumpType::Relative8bit => self.micro_op_queue.push_back(MicroOp::JumpAtBuffered8bitOffset),
                        JumpType::Direct16bit => self.micro_op_queue.push_back(MicroOp::JumpAtBuffered16bitAddr),
                    }
                    self.micro_op_queue.push_back(MicroOp::ClearInternalBuffer);
                    self.micro_op_queue.push_back(MicroOp::TickClock);
                }
                else {
                    self.micro_op_queue.push_back(MicroOp::ClearInternalBuffer);
                    self.micro_op_queue.push_back(MicroOp::Itik);
                }
                Ok(())
            },
            MicroOp::JumpAtBuffered16bitAddr => {
                if self.instr_additional_bytes.len() != 2 {
                    panic!("Length of cpu byte buffer is {} and not 2, undefined behavior", self.instr_additional_bytes.len());
                }
                let addr = ((self.instr_additional_bytes[1] as u16) << 8) + self.instr_additional_bytes[0] as u16;
                trace!("jump to address {:#06X}", addr);
                self.pc = addr;
                Ok(())
            },
            MicroOp::DecSP => {
                self.sp = self.sp.wrapping_sub(1);
                Ok(())
            },
            MicroOp::IncSP => {
                self.sp = self.sp.wrapping_add(1);
                Ok(())
            },
            MicroOp::CopyR8toSPAddr(r8) => {
                let val = match self.read_from_r8(r8) {
                    MicroOpR8Read::InstantRead(val) => val,
                    MicroOpR8Read::ReadFromHL => panic!("should not be reading from HL here"),
                };
                self.bus.borrow_mut().mem_write(self.sp, val)
            },
            MicroOp::CopySPAddrToR8(r8) => {
                let val = self.bus.borrow().mem_read(self.sp)?;
                self.write_to_r8(r8, val);
                Ok(())
            },
            MicroOp::CopyRegFtoSPAddr => {
                let val = self.f.into_bits() & 0xF0;
                self.bus.borrow_mut().mem_write(self.sp, val)
            },
            MicroOp::CopySPAddrToRegF => {
                let val = self.bus.borrow().mem_read(self.sp)?;
                self.f.set_z(val & 0b1000_0000 == 0b1000_0000);
                self.f.set_n(val & 0b0100_0000 == 0b0100_0000);
                self.f.set_h(val & 0b0010_0000 == 0b0010_0000);
                self.f.set_c(val & 0b0001_0000 == 0b0001_0000);
                Ok(())
            },
            MicroOp::CopyCurrentPCAddrPartToSPAddr(byte_part) => {
                if byte_part == 0 {
                    let byte = (self.pc & 0x00FF) as u8 ;
                    self.bus.borrow_mut().mem_write(self.sp, byte)
                }
                else if byte_part == 1 {
                    let byte = ((self.pc & 0xFF00) >> 8) as u8 ;
                    self.bus.borrow_mut().mem_write(self.sp, byte)
                }
                else {
                    panic!("byte_part should be 0 or 1, not {}", byte_part);
                }
            },
            MicroOp::CopySPAddrToBuffer16BytePart => {
                let byte = self.bus.borrow().mem_read(self.sp)?;
                self.instr_additional_bytes.push(byte);
                Ok(())
            },
            MicroOp::EvaluateConditionAndMakeCall(cond) => {
                /* evaluate
                    if true
                        itik
                        decr sp
                        tickclock
                        write msb
                        decr sp
                        tickclock
                        write lsb
                        make jump
                        clearbuffer
                        tickclock // only tickclock, no pc+1 as jump was done
                    if false
                        clearbuffer
                        itik
                */
                trace!("Microop evaluate before call with cond: {:?} f: {}", cond, self.f);
                let result = self.evaluate_condition(cond);
                trace!("Condition evaluation result: {}", result);
                if result {
                    self.micro_op_queue.push_back(MicroOp::Itik);
                    self.micro_op_queue.push_back(MicroOp::DecSP);
                    self.micro_op_queue.push_back(MicroOp::TickClock);
                    self.micro_op_queue.push_back(MicroOp::CopyCurrentPCAddrPartToSPAddr(1));
                    self.micro_op_queue.push_back(MicroOp::DecSP);
                    self.micro_op_queue.push_back(MicroOp::TickClock);
                    self.micro_op_queue.push_back(MicroOp::CopyCurrentPCAddrPartToSPAddr(0));
                    self.micro_op_queue.push_back(MicroOp::JumpAtBuffered16bitAddr);
                    self.micro_op_queue.push_back(MicroOp::ClearInternalBuffer);
                    self.micro_op_queue.push_back(MicroOp::TickClock);
                }
                else {
                    self.micro_op_queue.push_back(MicroOp::ClearInternalBuffer);
                    self.micro_op_queue.push_back(MicroOp::Itik);
                }
                Ok(())
            },
            MicroOp::EvaluateConditionAndMakeReturn(cond) => {
                trace!("Microop evaluate before return with cond: {:?} f: {}", cond, self.f);
                let result = self.evaluate_condition(cond);
                trace!("Condition evaluation result: {}", result);
                if result {
                    self.micro_op_queue.push_back(MicroOp::TickClock);
                    self.micro_op_queue.push_back(MicroOp::CopySPAddrToBuffer16BytePart);
                    self.micro_op_queue.push_back(MicroOp::IncSP);
                    self.micro_op_queue.push_back(MicroOp::TickClock);
                    self.micro_op_queue.push_back(MicroOp::CopySPAddrToBuffer16BytePart);
                    self.micro_op_queue.push_back(MicroOp::IncSP);
                    self.micro_op_queue.push_back(MicroOp::TickClock);
                    self.micro_op_queue.push_back(MicroOp::JumpAtBuffered16bitAddr);
                    self.micro_op_queue.push_back(MicroOp::ClearInternalBuffer);
                    self.micro_op_queue.push_back(MicroOp::TickClock);
                }
                else {
                    self.micro_op_queue.push_back(MicroOp::Itik);
                }
                Ok(())
            },
            MicroOp::WriteAToCptrHi => {
                let addr = 0xFF00 | self.c as u16;
                self.bus.borrow_mut().mem_write(addr, self.a)
            },
            MicroOp::WriteCptrHiToA =>{
                let addr = 0xFF00 | self.c as u16;
                self.a = self.bus.borrow().mem_read(addr)?;
                Ok(())
            },
            MicroOp::WriteAToBufferAsPtrHi => {
                if self.instr_additional_bytes.len() != 1 {
                    panic!("Length of cpu byte buffer is {} and not 1, undefined behavior", self.instr_additional_bytes.len());
                }
                let addr = 0xFF00 | self.instr_additional_bytes[0] as u16;
                self.bus.borrow_mut().mem_write(addr, self.a)
            },
            MicroOp::WriteBufferAsPtrHiToA => {
                if self.instr_additional_bytes.len() != 1 {
                    panic!("Length of cpu byte buffer is {} and not 1, undefined behavior", self.instr_additional_bytes.len());
                }
                let addr = 0xFF00 | self.instr_additional_bytes[0] as u16;
                self.a = self.bus.borrow().mem_read(addr)?;
                Ok(())
            },
            MicroOp::WriteBuffer16PtrToA => {
                if self.instr_additional_bytes.len() != 2 {
                    panic!("Length of cpu byte buffer is {} and not 2, undefined behavior", self.instr_additional_bytes.len());
                }
                let addr = ((self.instr_additional_bytes[1] as u16) << 8)  | self.instr_additional_bytes[0] as u16;
                self.a = self.bus.borrow().mem_read(addr)?;
                Ok(())
            },
            MicroOp::WriteAtoBuffer16Ptr => {
                if self.instr_additional_bytes.len() != 2 {
                    panic!("Length of cpu byte buffer is {} and not 2, undefined behavior", self.instr_additional_bytes.len());
                }
                let addr = ((self.instr_additional_bytes[1] as u16) << 8)  | self.instr_additional_bytes[0] as u16;
                self.bus.borrow_mut().mem_write(addr, self.a)
            },
            MicroOp::CopyHLtoSP => {
                self.sp = self.read_hl();
                Ok(())
            },
            MicroOp::AddBufferAsE8toSP => {
                if self.instr_additional_bytes.len() != 1 {
                    panic!("Length of cpu byte buffer is {} and not 1, undefined behavior", self.instr_additional_bytes.len());
                }
                let result = perform_ADD_signed_to_SP(self, self.instr_additional_bytes[0] as i8);
                self.sp = result;
                Ok(())
            },
            MicroOp::CopyBufferAsE8PlusSPtoHL => {
                if self.instr_additional_bytes.len() != 1 {
                    panic!("Length of cpu byte buffer is {} and not 1, undefined behavior", self.instr_additional_bytes.len());
                }
                let result = perform_ADD_signed_to_SP(self, self.instr_additional_bytes[0] as i8);
                self.write_hl(result);
                Ok(())
            },
        }
    }




    pub fn read_from_r8(&self, reg: R8) -> MicroOpR8Read {
        match reg {
            R8(0) => MicroOpR8Read::InstantRead(self.b),
            R8(1) => MicroOpR8Read::InstantRead(self.c),
            R8(2) => MicroOpR8Read::InstantRead(self.d),
            R8(3) => MicroOpR8Read::InstantRead(self.e),
            R8(4) => MicroOpR8Read::InstantRead(self.h),
            R8(5) => MicroOpR8Read::InstantRead(self.l),
            R8(6) => MicroOpR8Read::ReadFromHL,
            R8(7) => MicroOpR8Read::InstantRead(self.a),
            _ => panic!("reg number too high")
        }
    }

    pub fn write_to_r8(&mut self, reg: R8, val: u8) -> MicroOpR8Write {
        match reg {
            R8(0) => {self.b = val; return MicroOpR8Write::InstantWrite;},
            R8(1) => {self.c = val; return MicroOpR8Write::InstantWrite;},
            R8(2) => {self.d = val; return MicroOpR8Write::InstantWrite;},
            R8(3) => {self.e = val; return MicroOpR8Write::InstantWrite;},
            R8(4) => {self.h = val; return MicroOpR8Write::InstantWrite;},
            R8(5) => {self.l = val; return MicroOpR8Write::InstantWrite;},
            R8(6) => return MicroOpR8Write::WriteToHL,
            R8(7) => {self.a = val; return MicroOpR8Write::InstantWrite;},
            _ => panic!("reg number too high")
        }
    }

    // r16mem -> bc de hl+ hl-
    pub fn read_from_r16mem(&mut self, reg: R16) -> u16 {
        match reg {
            R16(0) => self.read_bc(),
            R16(1) => self.read_de(),
            R16(2) => {
                let val = self.read_hl();
                self.write_hl(val + 1);
                val
            },
            R16(3) => {
                let val = self.read_hl();
                self.write_hl(val - 1);
                val
            },
            _ => panic!("reg number too high")
        }
    }

    // r16mem -> bc de hl+ hl-
    /*pub fn write_to_r16mem(&mut self, reg: R16, val: u16) {
        match reg {
            R16(0) => self.write_bc(val),
            R16(1) => self.write_de(val),
            R16(2) => {
                let val = self.read_hl();
                self.write_hl(val + 1);
                val
            },
            R16(3) => {
                let val = self.read_hl();
                self.write_hl(val - 1);
                val
            },
            _ => panic!("reg number too high")
        }
    }*/

    pub fn write_to_r16(&mut self, reg: R16, val: u16) {
        match reg {
            R16(0) => self.write_bc(val),
            R16(1) => self.write_de(val),
            R16(2) => self.write_hl(val),
            R16(3) => self.sp = val,
            _ => panic!("reg number too high")
        }
    }

    pub fn read_from_r16(&mut self, reg: R16) -> u16 {
        match reg {
            R16(0) => self.read_bc(),
            R16(1) => self.read_de(),
            R16(2) => self.read_hl(),
            R16(3) => self.sp,
            _ => panic!("reg number too high")
        }
    }

    pub fn store_16_bit_to_buffer(&mut self, val: u16) {
        let byte1 = (val & 0xFF) as u8;
        let byte2 = (val >> 8) as u8;
        self.instr_additional_bytes.push(byte1);
        self.instr_additional_bytes.push(byte2);
    }

    pub fn evaluate_condition(&mut self, cond: Cond) -> bool {
        match cond {
            Cond(0) => { // NZ
                !self.f.z()
            },
            Cond(1) => { // Z
                self.f.z()
            },
            Cond(2) => { // NC
                !self.f.c()
            },
            Cond(3) => { // C
                self.f.c()
            },
            _ => panic!("cond number too high")
        }
    }

    pub fn read_r8_and_do_something(&mut self, reg: R8, func: fn(&mut CPU, u8)) -> Vec<MicroOp> {
        let micro_op = self.read_from_r8(reg);
        match micro_op {
            MicroOpR8Read::InstantRead(val) => {
                func(self, val);
                return vec![MicroOp::Itik];
            },
            MicroOpR8Read::ReadFromHL => 
                return vec![
                    MicroOp::TickClock,
                    MicroOp::ReadFromHLPointerAndDoSomething(func),
                    MicroOp::Itik
                    ]
        }
    }

    pub fn read_r8_and_do_bit_ops_1HL_cycle(&mut self, reg: R8, bit_index: u8, func: fn(&mut CPU, u8, u8)) -> Vec<MicroOp> {
        let micro_op = self.read_from_r8(reg);
        match micro_op {
            MicroOpR8Read::InstantRead(val) => {
                func(self, val, bit_index);
                return vec![MicroOp::Itik];
            },
            MicroOpR8Read::ReadFromHL => 
                return vec![
                    MicroOp::TickClock,
                    MicroOp::ReadFromHLPointerAndDoBitOps(func, bit_index),
                    MicroOp::Itik
                ]
        }
    }

    pub fn read_r8_and_do_bit_ops_2HL_cycle(&mut self, reg: R8, bit_index: u8, func: fn(&mut CPU, u8, u8) -> u8) -> Vec<MicroOp> {
        let micro_op = self.read_from_r8(reg);
        match micro_op {
            MicroOpR8Read::InstantRead(val) => {
                let result_val = func(self, val, bit_index);
                let _ = self.write_to_r8(reg, result_val); // guaranteed to be InstantWrite
                return vec![MicroOp::Itik];
            },
            MicroOpR8Read::ReadFromHL => 
                return vec![
                    MicroOp::TickClock,
                    MicroOp::ReadFromHLPointerAndDoBitOpsIntoBuffer(func, bit_index),
                    MicroOp::TickClock,
                    MicroOp::WriteBufferToHLPointer,
                    MicroOp::Itik,
                ]
        }
    }

    pub fn unary_operation_on_r8(&mut self, reg: R8, func: fn(&mut CPU, u8) -> u8) -> Vec<MicroOp> {
        let micro_op1 = self.read_from_r8(reg);
        match micro_op1 {
            MicroOpR8Read::InstantRead(val) => {
                let result_val = func(self, val);
                let _ = self.write_to_r8(reg, result_val); // guaranteed to be InstantWrite
                return vec![MicroOp::Itik];
            },
            MicroOpR8Read::ReadFromHL => {
                return vec![
                    MicroOp::TickClock,
                    MicroOp::ReadFromHLPointerAndDoSomethingIntoBuffer(func),
                    MicroOp::TickClock,
                    MicroOp::WriteBufferToHLPointer,
                    MicroOp::Itik,

                ];
            },
        }
    }

    /*
        allow comparison with blargg test roms instructions dumps
     */
    pub fn single_line_display(&self) -> String {
        format!("A: {:02X} F: {:02X} B: {:02X} C: {:02X} D: {:02X} E: {:02X} H: {:02X} L: {:02X} SP: {:04X} PC: 00:{:04X} ({:02X} {:02X} {:02X} {:02X})",
            self.a,
            self.f.into_bits(),
            self.b,
            self.c,
            self.d,
            self.e,
            self.h,
            self.l,
            self.sp,
            self.pc,
            self.bus.borrow().memory[self.pc as usize],
            self.bus.borrow().memory[self.pc as usize + 1],
            self.bus.borrow().memory[self.pc as usize + 2],
            self.bus.borrow().memory[self.pc as usize + 3],

        )
    }

    pub fn handle_interrupt(&mut self, int: GBInterrupt) -> Result<Vec<MicroOp>, InterruptSignal> {
        trace!("Handle interrupt type: {:?}", int);
        self.ime = false;
        // reset corresponding IF flag
        let mut IF_reg = self.bus.borrow().mem_read(bus::IF_a)?;
        match int {
            GBInterrupt::Vblank => {
                IF_reg &= !0b0000_0001;
            },
            GBInterrupt::Stat => {
                IF_reg &= !0b0000_0010;
            },
            GBInterrupt::Timer => {
                IF_reg &= !0b0000_0100;
            },
            GBInterrupt::Serial => {
                IF_reg &= !0b0000_1000;
            },
            GBInterrupt::Joypad => {
                IF_reg &= !0b0001_0000;
            },
        }
        self.bus.borrow_mut().mem_write(bus::IF_a, IF_reg)?;

        // make call to handler = RST to interrupt handler address
        // should take 5 M-cycles
        // again see https://www.reddit.com/r/EmuDev/comments/1eklgl3/comment/lgm925x

        trace!("Call addr: {:#04X}", int.clone() as u16);
        self.instr_additional_bytes.push(int as u8);
        self.instr_additional_bytes.push(0x00);
        let micro_ops = vec![
            MicroOp::TickClock,
            MicroOp::DecSP,
            MicroOp::TickClock,
            MicroOp::CopyCurrentPCAddrPartToSPAddr(1),
            MicroOp::DecSP,
            MicroOp::TickClock,
            MicroOp::CopyCurrentPCAddrPartToSPAddr(0),
            MicroOp::JumpAtBuffered16bitAddr,
            MicroOp::ClearInternalBuffer,
            MicroOp::TickClock,
            MicroOp::TickClock, // one more cycle than normal RST
        ];

        Ok(micro_ops)
    }


}



#[cfg(test)]
mod tests {
    use opcode_parser::parse_opcode_file;

    use crate::bus::InterruptHandlers;

    use super::*;

   
    struct TestContext {
        opcode_file: OpcodeFile,
        bus: Rc<RefCell<Bus>>
    }

    fn setup<'a>() -> TestContext {
        let bus = Rc::new(RefCell::new(Bus::new(InterruptHandlers::new())));
        let opcode_file = parse_opcode_file("opcodes.json");
        TestContext {
            bus,
            opcode_file
        }
    }

    #[test]
    fn test_read_af() {
        let mut ctx = setup();
        let mut cpu = CPU::new(&mut ctx.bus, &ctx.opcode_file);
        cpu.a = 0x7C;
        cpu.f.set_z(true);
        assert_eq!(cpu.f.into_bits(), 0x80);
        assert_eq!(cpu.read_af(), 0x7C80);
    }

    #[test]
    fn test_read_bc() {
        let mut ctx = setup();
        let mut cpu = CPU::new(&mut ctx.bus, &ctx.opcode_file);
        cpu.b = 0x7C;
        cpu.c = 0xD3;
        assert_eq!(cpu.read_bc(), 0x7CD3);
    }

    #[test]
    fn test_read_de() {
        let mut ctx = setup();
        let mut cpu = CPU::new(&mut ctx.bus, &ctx.opcode_file);
        cpu.d = 0x7C;
        cpu.e = 0xD3;
        assert_eq!(cpu.read_de(), 0x7CD3);
    }

    #[test]
    fn test_read_hl() {
        let mut ctx = setup();
        let mut cpu = CPU::new(&mut ctx.bus, &ctx.opcode_file);
        cpu.h = 0x7C;
        cpu.l = 0xD3;
        assert_eq!(cpu.read_hl(), 0x7CD3);
    }

    #[test]
    fn test_write_bc() {
        let mut ctx = setup();
        let mut cpu = CPU::new(&mut ctx.bus, &ctx.opcode_file);
        assert_eq!(cpu.b, 0x00);
        assert_eq!(cpu.c, 0x00);
        cpu.write_bc(0x8E4F);
        assert_eq!(cpu.b, 0x8E);
        assert_eq!(cpu.c, 0x4F);
    }

    #[test]
    fn test_write_de() {
        let mut ctx = setup();
        let mut cpu = CPU::new(&mut ctx.bus, &ctx.opcode_file);
        assert_eq!(cpu.d, 0x00);
        assert_eq!(cpu.e, 0x00);
        cpu.write_de(0x8E4F);
        assert_eq!(cpu.d, 0x8E);
        assert_eq!(cpu.e, 0x4F);
    }

    #[test]
    fn test_write_hl() {
        let mut ctx = setup();
        let mut cpu = CPU::new(&mut ctx.bus, &ctx.opcode_file);
        assert_eq!(cpu.h, 0x00);
        assert_eq!(cpu.l, 0x00);
        cpu.write_hl(0x8E4F);
        assert_eq!(cpu.h, 0x8E);
        assert_eq!(cpu.l, 0x4F);
    }

}