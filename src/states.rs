use crate::{bus::{self, Bus}, cpu::{CurrentInstruction, Freg, CPU}, ppu::PPU};




#[derive(Debug, Default)]
    pub struct MemChunk {
    pub bytes: Vec<u8>,
    pub current_addr_index: u16,
    pub chunk_start: u16
}

#[derive(Default)]
pub struct CPUState {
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
    pub ie_reg: u8,
    pub if_reg: u8,
    pub tima_reg: u8,

    pub buffer: Vec<u8>,
    pub current_instr: CurrentInstruction,

    pub pc_surrounding_mem: MemChunk,
    pub sp_surrounding_mem: MemChunk,
    pub add_addr_surrounding_mem: MemChunk,
}
impl CPUState {
    pub fn from_cpu(cpu: &CPU, add_addr_watched: u16) -> Self {
        return CPUState { 
            a: cpu.a, 
            f: cpu.f,
            b: cpu.b,
            c: cpu.c,
            d: cpu.d,
            e: cpu.e,
            h: cpu.h,
            l: cpu.l,
        
            sp: cpu.sp,
            pc: cpu.pc,

            ime: cpu.ime,
            ie_reg: cpu.bus.borrow().memory[bus::IE_a as usize],
            if_reg: cpu.bus.borrow().memory[bus::IF_a as usize],
            tima_reg: cpu.bus.borrow().memory[bus::TIMA_a as usize],

            buffer: cpu.instr_additional_bytes.clone(),
            current_instr: cpu.current_instr.clone(),

            pc_surrounding_mem: Self::mem_range_from_ptr(cpu, cpu.pc, 2),
            sp_surrounding_mem: Self::mem_range_from_ptr(cpu, cpu.sp, 2),
            add_addr_surrounding_mem: Self::mem_range_from_ptr(cpu, add_addr_watched, 2),
        
        };
    }

    fn mem_range_from_ptr(cpu: &CPU, addr: u16, surrounding_rows: u8) -> MemChunk {
        let ptr_row = addr / 16;
        let ptr_col = addr % 16;
        
        let (range_min_addr, addr_index, start_addr) = if ptr_row < surrounding_rows as u16 {
            let restricted_range = ptr_row;
            (
                ptr_row * 16 - (16 * restricted_range), 
                restricted_range * 16 + ptr_col, 
                (ptr_row - restricted_range) * 16
            )
        } else {
            (
                ptr_row * 16 - (16 * surrounding_rows as u16), 
                surrounding_rows as u16 * 16 + ptr_col,
                (ptr_row - surrounding_rows as u16) * 16
            )
        };
        
        let (_, is_overflow) = (ptr_row * 16).overflowing_add(surrounding_rows as u16 * 16);
        let range_max_addr = if is_overflow {
            u16::MAX
        } else {
            ptr_row * 16 + (16 * (surrounding_rows as u16 + 1)) - 1
        };
        
        //debug!("{} {}  -- {:#06X} {:#06X}", ptr_row, ptr_col, range_min_addr, range_max_addr);

        return MemChunk {
            bytes: cpu.bus.borrow().memory[range_min_addr as usize..=range_max_addr as usize].to_vec(),
            current_addr_index: addr_index,
            chunk_start: start_addr,
        };
    }
}


pub struct VRamState {
    pub block0: [u8; 128*16],
}
impl VRamState {
    pub fn from_bus(bus: &Bus) -> Self {
        let mut block0 = [0u8; 128*16];
        block0.clone_from_slice(&bus.memory[0x8000..(0x8000 + 128*16)]);
        return VRamState { block0 };
    }
}
impl Default for VRamState {
    fn default() -> Self {
        Self { block0: [0u8; 128*16] }
    }
}

#[derive(Default)]
pub struct PPUState {
    pub line_tick: u64,

    pub ly: u8,
    pub lcdc: u8,
    pub stat: u8,
    pub lyc: u8,
}
impl PPUState {
    pub fn from_ppu(ppu: &PPU) -> Self {
        return PPUState {
            line_tick: ppu.line_tick,
            ly: ppu.bus.borrow().direct_ppu_read(ppu, bus::LY_a),
            lcdc: ppu.bus.borrow().direct_ppu_read(ppu, bus::LCDC_a),
            stat: ppu.bus.borrow().direct_ppu_read(ppu, bus::STAT_a),
            lyc: ppu.bus.borrow().direct_ppu_read(ppu, bus::LYC_a),
        };
    }
}

pub struct GameBoyState {
    pub cpu_state: CPUState,
    pub vram_state: VRamState,
    pub ppu_state: PPUState,
    pub screen: Box<[u8; 256*256]>,
}
impl Default for GameBoyState {
    fn default() -> Self {
        Self { 
            cpu_state: Default::default(), 
            vram_state: Default::default(), 
            ppu_state: Default::default(), 
            screen: Box::new([0; 256*256]) }
    }
}
impl GameBoyState {
    pub fn new(cpu_state: CPUState, vram_state: VRamState, ppu_state: PPUState, screen: Box<[u8; 256*256]>) -> Self {
        return GameBoyState { cpu_state, vram_state, ppu_state, screen };
    }
}