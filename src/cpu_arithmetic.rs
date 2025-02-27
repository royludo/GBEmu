#![allow(non_snake_case)]

use log::trace;

use crate::cpu::CPU;


pub fn check_add_half_carry(a: u8, b: u8) -> bool {
    return (((a & 0xf) + (b & 0xf)) & 0x10) == 0x10;
}

pub fn check_sub_half_carry(a: u8, b: u8) -> bool {
    return (a & 0xf) < (b & 0xf);
}

pub fn check_add_half_carry_u16_high_byte(a: u16, b: u16) -> bool {
    return (((a & 0x0fff) + (b & 0x0fff)) & 0x1000) == 0x1000;
}
 
pub fn perform_ADD_to_A(cpu: &mut CPU, val: u8) {
    let (result, is_overflow) = cpu.a.overflowing_add(val);
    let is_half_carry = check_add_half_carry(cpu.a, val);
    trace!("result: {:#04X} overflow? {}", result, is_overflow);
    cpu.a = result;
    cpu.f.set_z(cpu.a == 0);
    cpu.f.set_n(false);
    cpu.f.set_h(is_half_carry);
    cpu.f.set_c(is_overflow);
}
 
// ADD and then ADD 1 more if carry is there
pub fn perform_ADC_to_A(cpu: &mut CPU, val: u8) {
    let is_carry_present = cpu.f.c() as u8;
    let (result, is_overflow1) = cpu.a.overflowing_add(val);
    let (result2, is_overflow2) = result.overflowing_add(is_carry_present);
    let is_half_carry1 = check_add_half_carry(cpu.a, val);
    let is_half_carry2 = check_add_half_carry(result, is_carry_present);
    trace!("result: {:#04X} overflow? {}", result2, is_overflow1 | is_overflow2);
    cpu.a = result2;
    cpu.f.set_z(cpu.a == 0);
    cpu.f.set_n(false);
    cpu.f.set_h(is_half_carry1 | is_half_carry2);
    cpu.f.set_c(is_overflow1 | is_overflow2);
}

pub fn perform_SUB_from_A(cpu: &mut CPU, val: u8) {
    let (result, is_overflow) = cpu.a.overflowing_sub(val);
    let is_half_carry = check_sub_half_carry(cpu.a, val);
    trace!("result: {:#04X} overflow? {}", result, is_overflow);
    cpu.a = result;
    cpu.f.set_z(cpu.a == 0);
    cpu.f.set_n(true);
    cpu.f.set_h(is_half_carry);
    cpu.f.set_c(is_overflow);
}

// SUB and then SUB 1 more if carry is there
pub fn perform_SBC_from_A(cpu: &mut CPU, val: u8) {
    let is_carry_present = cpu.f.c() as u8;
    let (result, is_overflow1) = cpu.a.overflowing_sub(val);
    let (result2, is_overflow2) = result.overflowing_sub(is_carry_present);
    let is_half_carry1 = check_sub_half_carry(cpu.a, val);
    let is_half_carry2 = check_sub_half_carry(result, is_carry_present);
    trace!("result: {:#04X} overflow? {}", result2, is_overflow1 | is_overflow2);
    cpu.a = result2;
    cpu.f.set_z(cpu.a == 0);
    cpu.f.set_n(true);
    cpu.f.set_h(is_half_carry1 | is_half_carry2);
    cpu.f.set_c(is_overflow1 | is_overflow2);
}

pub fn perform_AND_to_A(cpu: &mut CPU, val: u8) {
    let result= cpu.a & val;
    trace!("result: {:#04X}", result);
    cpu.a = result;
    cpu.f.set_z(cpu.a == 0);
    cpu.f.set_n(false);
    cpu.f.set_h(true);
    cpu.f.set_c(false);
}

pub fn perform_XOR_to_A(cpu: &mut CPU, val: u8) {
    let result= cpu.a ^ val;
    trace!("result: {:#04X}", result);
    cpu.a = result;
    cpu.f.set_z(cpu.a == 0);
    cpu.f.set_n(false);
    cpu.f.set_h(false);
    cpu.f.set_c(false);
}

pub fn perform_OR_to_A(cpu: &mut CPU, val: u8) {
    let result= cpu.a | val;
    trace!("result: {:#04X}", result);
    cpu.a = result;
    cpu.f.set_z(cpu.a == 0);
    cpu.f.set_n(false);
    cpu.f.set_h(false);
    cpu.f.set_c(false);
}

pub fn perform_CP_to_A(cpu: &mut CPU, val: u8) {
    let (result, is_overflow) = cpu.a.overflowing_sub(val);
    let is_half_carry = check_sub_half_carry(cpu.a, val);
    trace!("result: {:#04X} overflow? {}", result, is_overflow);
    cpu.f.set_z(result == 0);
    cpu.f.set_n(true);
    cpu.f.set_h(is_half_carry);
    cpu.f.set_c(is_overflow);
}

pub fn perform_INC_on_val(cpu: &mut CPU, val: u8) -> u8 {
    let (result, is_overflow) = val.overflowing_add(1);
    let is_half_carry = check_add_half_carry(val, 1);
    trace!("result: {:#04X} overflow? {}", result, is_overflow);
    cpu.f.set_z(result == 0);
    cpu.f.set_n(false);
    cpu.f.set_h(is_half_carry);
    return result;
}

pub fn perform_DEC_on_val(cpu: &mut CPU, val: u8) -> u8 {
    let (result, is_overflow) = val.overflowing_sub(1);
    let is_half_carry = check_sub_half_carry(val, 1);
    trace!("result: {:#04X} overflow? {}", result, is_overflow);
    cpu.f.set_z(result == 0);
    cpu.f.set_n(true);
    cpu.f.set_h(is_half_carry);
    return result;
}

pub fn perform_RLC_on_val(cpu: &mut CPU, val: u8) -> u8 {
    let result = val.rotate_left(1);
    cpu.f.set_z(result == 0);
    cpu.f.set_n(false);
    cpu.f.set_h(false);
    cpu.f.set_c(result & 0x01 == 1);
    return result;
}

pub fn perform_RRC_on_val(cpu: &mut CPU, val: u8) -> u8 {
    let result = val.rotate_right(1);
    cpu.f.set_z(result == 0);
    cpu.f.set_n(false);
    cpu.f.set_h(false);
    cpu.f.set_c(val & 0x01 == 1);
    return result;
}

pub fn perform_RL_on_val(cpu: &mut CPU, val: u8) -> u8 {
    let last_bit = (val & 0b1000_0000) >> 7;
    let carry = cpu.f.c() as u8;
    let mut result = val << 1;
    cpu.f.set_c(last_bit == 1);
    result = result | carry;

    cpu.f.set_z(result == 0);
    cpu.f.set_n(false);
    cpu.f.set_h(false);

    return result;
}

pub fn perform_RR_on_val(cpu: &mut CPU, val: u8) -> u8 {
    let first_bit = val & 0b0000_0001;
    let carry = cpu.f.c() as u8;
    let mut result = val >> 1;
    cpu.f.set_c(first_bit == 1);
    result = result | (carry << 7);

    cpu.f.set_z(result == 0);
    cpu.f.set_n(false);
    cpu.f.set_h(false);

    return result;
}

pub fn perform_SLA_on_val(cpu: &mut CPU, val: u8) -> u8 {
    let last_bit = (val & 0b1000_0000) >> 7;
    let result = val << 1;
    cpu.f.set_z(result == 0);
    cpu.f.set_n(false);
    cpu.f.set_h(false);
    cpu.f.set_c(last_bit == 1);
    return result;
}

pub fn perform_SRA_on_val(cpu: &mut CPU, val: u8) -> u8 {
    let last_bit_same_pos = val & 0b1000_0000;
    let first_bit = val & 0b0000_0001;
    let mut result = val >> 1;
    result = result | last_bit_same_pos; 
    cpu.f.set_z(result == 0);
    cpu.f.set_n(false);
    cpu.f.set_h(false);
    cpu.f.set_c(first_bit == 1);
    return result;
}

pub fn perform_SRL_on_val(cpu: &mut CPU, val: u8) -> u8 {
    let first_bit = val & 0b0000_0001;
    let result = val >> 1;
    cpu.f.set_z(result == 0);
    cpu.f.set_n(false);
    cpu.f.set_h(false);
    cpu.f.set_c(first_bit == 1);
    return result;
}

pub fn perform_SWAP_on_val(cpu: &mut CPU, val: u8) -> u8 {
    let hi_bits = (val & 0b1111_0000) >> 4;
    let lo_bits = (val & 0b0000_1111) << 4;
    let result = hi_bits | lo_bits;
    cpu.f.set_z(result == 0);
    cpu.f.set_n(false);
    cpu.f.set_h(false);
    cpu.f.set_c(false);
    return result;
}

pub fn perform_BIT_on_val(cpu: &mut CPU, val: u8, bit_index: u8) {
    let bit = val & (0b0000_0001 << bit_index); // bit is not aligned right
    cpu.f.set_z(bit == 0);
    cpu.f.set_n(false);
    cpu.f.set_h(true);
}

pub fn perform_RES_on_val(_cpu: &mut CPU, val: u8, bit_index: u8) -> u8 {
    let result = val & !(0b0000_0001 << bit_index);
    return result;
}

pub fn perform_SET_on_val(_cpu: &mut CPU, val: u8, bit_index: u8) -> u8 {
    let result = val | (0b0000_0001 << bit_index);
    return result;
}

pub fn perform_ADD_to_HL_16(cpu: &mut CPU, val: u16) -> u16 {
    let (result, is_overflow) = cpu.read_hl().overflowing_add(val);
    let is_half_carry = check_add_half_carry_u16_high_byte(cpu.read_hl(), val);
    trace!("result: {:#06X} overflow? {}", result, is_overflow);
    cpu.f.set_n(false);
    cpu.f.set_h(is_half_carry);
    cpu.f.set_c(is_overflow);
    return result;
}

pub fn perform_ADD_signed_to_SP(cpu: &mut CPU, val: i8) -> u16 {
    let sp_lo = (cpu.sp & 0x00FF) as u8;
    let (result, is_overflow) = sp_lo.overflowing_add(val as u8);
    let is_half_carry = check_add_half_carry(sp_lo, val as u8);
    cpu.f.set_z(false);
    cpu.f.set_n(false);
    cpu.f.set_h(is_half_carry);
    cpu.f.set_c(is_overflow);
    let (true_result, _) = cpu.sp.overflowing_add_signed(val as i16);
    return true_result;
}


#[cfg(test)]
mod tests {
    use std::{cell::RefCell, rc::Rc};

    use crate::bus::{Bus, InterruptHandlers};
    use opcode_parser::{parse_opcode_file, OpcodeFile};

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
    fn test_add_to_a_result_0() {
        let mut ctx = setup();
        let mut cpu = CPU::new(&mut ctx.bus, &ctx.opcode_file);
        cpu.a = 0xFF;
        let _ = perform_ADD_to_A(&mut cpu, 0x01);
        assert!(cpu.f.z() == true);
        assert!(cpu.f.n() == false);
        assert!(cpu.f.h() == true);
        assert!(cpu.f.c() == true);
        assert!(cpu.a == 0);
        
    }

    #[test]
    fn test_add_to_a_nocarry() {
        let mut ctx = setup();
        let mut cpu = CPU::new(&mut ctx.bus, &ctx.opcode_file);
        cpu.a = 0x01;
        let _ = perform_ADD_to_A(&mut cpu, 0x02);
        assert!(cpu.f.z() == false);
        assert!(cpu.f.n() == false);
        assert!(cpu.f.h() == false);
        assert!(cpu.f.c() == false);
        assert!(cpu.a == 0x03);
    }

    #[test]
    fn test_add_to_a_only_halfcarry() {
        let mut ctx = setup();
        let mut cpu = CPU::new(&mut ctx.bus, &ctx.opcode_file);
        cpu.a = 0x0F;
        let _ = perform_ADD_to_A(&mut cpu, 0x01);
        assert!(cpu.f.z() == false);
        assert!(cpu.f.n() == false);
        assert!(cpu.f.h() == true);
        assert!(cpu.f.c() == false);
        assert!(cpu.a == 0x10);
    }

    #[test]
    fn test_adc_to_a_result_0() {
        let mut ctx = setup();
        let mut cpu = CPU::new(&mut ctx.bus, &ctx.opcode_file);
        cpu.a = 0xFF;
        let _ = perform_ADC_to_A(&mut cpu, 0x01);
        assert!(cpu.f.z() == true);
        assert!(cpu.f.n() == false);
        assert!(cpu.f.h() == true);
        assert!(cpu.f.c() == true);
        assert!(cpu.a == 0);
    }

    #[test]
    fn test_adc_to_a_nocarry() {
        let mut ctx = setup();
        let mut cpu = CPU::new(&mut ctx.bus, &ctx.opcode_file);
        cpu.a = 0x01;
        let _ = perform_ADC_to_A(&mut cpu, 0x02);
        assert!(cpu.f.z() == false);
        assert!(cpu.f.n() == false);
        assert!(cpu.f.h() == false);
        assert!(cpu.f.c() == false);
        assert!(cpu.a == 0x03);
    }

    #[test]
    fn test_adc_to_a_only_halfcarry() {
        let mut ctx = setup();
        let mut cpu = CPU::new(&mut ctx.bus, &ctx.opcode_file);
        cpu.a = 0x0F;
        let _ = perform_ADC_to_A(&mut cpu, 0x01);
        assert!(cpu.f.z() == false);
        assert!(cpu.f.n() == false);
        assert!(cpu.f.h() == true);
        assert!(cpu.f.c() == false);
        assert!(cpu.a == 0x10);
    }

    #[test]
    fn test_adc_to_a_withcarry() {
        let mut ctx = setup();
        let mut cpu = CPU::new(&mut ctx.bus, &ctx.opcode_file);
        cpu.a = 0xFF;
        let _ = perform_ADD_to_A(&mut cpu, 0x01);
        assert!(cpu.f.z() == true);
        assert!(cpu.f.n() == false);
        assert!(cpu.f.h() == true);
        assert!(cpu.f.c() == true);
        assert!(cpu.a == 0);
        let _ = perform_ADC_to_A(&mut cpu, 0x02);
        assert!(cpu.f.z() == false);
        assert!(cpu.f.n() == false);
        assert!(cpu.f.h() == false);
        assert!(cpu.f.c() == false);
        assert!(cpu.a == 0x03);
    }

    #[test]
    fn test_sub_to_a_result_0() {
        let mut ctx = setup();
        let mut cpu = CPU::new(&mut ctx.bus, &ctx.opcode_file);
        cpu.a = 0x03;
        let _ = perform_SUB_from_A(&mut cpu, 0x03);
        assert!(cpu.f.z() == true);
        assert!(cpu.f.n() == true);
        assert!(cpu.f.h() == false);
        assert!(cpu.f.c() == false);
        assert!(cpu.a == 0);
    }

    #[test]
    fn test_sub_to_a_nocarry() {
        let mut ctx = setup();
        let mut cpu = CPU::new(&mut ctx.bus, &ctx.opcode_file);
        cpu.a = 0xFF;
        let _ = perform_SUB_from_A(&mut cpu, 0x02);
        assert!(cpu.f.z() == false);
        assert!(cpu.f.n() == true);
        assert!(cpu.f.h() == false);
        assert!(cpu.f.c() == false);
        assert!(cpu.a == 0xFD);
    }

    #[test]
    fn test_sub_to_a_only_halfcarry() {
        let mut ctx = setup();
        let mut cpu = CPU::new(&mut ctx.bus, &ctx.opcode_file);
        cpu.a = 0x11;
        let _ = perform_SUB_from_A(&mut cpu, 0x02);
        assert!(cpu.f.z() == false);
        assert!(cpu.f.n() == true);
        assert!(cpu.f.h() == true);
        assert!(cpu.f.c() == false);
        assert!(cpu.a == 0x0F);
    }

    #[test]
    fn test_sub_to_a_fullcarry() {
        let mut ctx = setup();
        let mut cpu = CPU::new(&mut ctx.bus, &ctx.opcode_file);
        cpu.a = 0x02;
        let _ = perform_SUB_from_A(&mut cpu, 0x03);
        assert!(cpu.f.z() == false);
        assert!(cpu.f.n() == true);
        assert!(cpu.f.h() == true);
        assert!(cpu.f.c() == true);
        assert!(cpu.a == 0xFF);
    }

    #[test]
    fn test_sbc_to_a_result_0() {
        let mut ctx = setup();
        let mut cpu = CPU::new(&mut ctx.bus, &ctx.opcode_file);
        cpu.a = 0x03;
        let _ = perform_SBC_from_A(&mut cpu, 0x03);
        assert!(cpu.f.z() == true);
        assert!(cpu.f.n() == true);
        assert!(cpu.f.h() == false);
        assert!(cpu.f.c() == false);
        assert!(cpu.a == 0);
    }

    #[test]
    fn test_sbc_to_a_result_0_with_prev_carry() {
        let mut ctx = setup();
        let mut cpu = CPU::new(&mut ctx.bus, &ctx.opcode_file);
        cpu.a = 0x03;
        let _ = perform_SBC_from_A(&mut cpu, 0x04);
        let _ = perform_SBC_from_A(&mut cpu, 0xFE); // with carry we sub FF
        assert!(cpu.f.z() == true);
        assert!(cpu.f.n() == true);
        assert!(cpu.f.h() == false);
        assert!(cpu.f.c() == false);
        assert!(cpu.a == 0);
    }

    #[test]
    fn test_sbc_to_a_only_halfcarry() {
        let mut ctx = setup();
        let mut cpu = CPU::new(&mut ctx.bus, &ctx.opcode_file);
        cpu.a = 0x11;
        let _ = perform_SBC_from_A(&mut cpu, 0x02);
        assert!(cpu.f.z() == false);
        assert!(cpu.f.n() == true);
        assert!(cpu.f.h() == true);
        assert!(cpu.f.c() == false);
        assert!(cpu.a == 0x0F);
    }

    #[test]
    fn test_sbc_to_a_fullcarry_with_prev_carry() {
        let mut ctx = setup();
        let mut cpu = CPU::new(&mut ctx.bus, &ctx.opcode_file);
        cpu.a = 0x02;
        cpu.f.set_c(true);
        let _ = perform_SBC_from_A(&mut cpu, 0x02);
        assert!(cpu.f.z() == false);
        assert!(cpu.f.n() == true);
        assert!(cpu.f.h() == true);
        assert!(cpu.f.c() == true);
        assert!(cpu.a == 0xFF);
    }

    #[test]
    fn test_and_to_a() {
        let mut ctx = setup();
        let mut cpu = CPU::new(&mut ctx.bus, &ctx.opcode_file);
        cpu.a = 0b1110_1011;
        let _ = perform_AND_to_A(&mut cpu, 0b0010_1111);
        assert!(cpu.f.z() == false);
        assert!(cpu.f.n() == false);
        assert!(cpu.f.h() == true);
        assert!(cpu.f.c() == false);
        assert!(cpu.a == 0b0010_1011);
    }

    #[test]
    fn test_and_to_a_res0() {
        let mut ctx = setup();
        let mut cpu = CPU::new(&mut ctx.bus, &ctx.opcode_file);
        cpu.a = 0b1110_1011;
        let _ = perform_AND_to_A(&mut cpu, 0b0001_0100);
        assert!(cpu.f.z() == true);
        assert!(cpu.f.n() == false);
        assert!(cpu.f.h() == true);
        assert!(cpu.f.c() == false);
        assert!(cpu.a == 0);
    }

    #[test]
    fn test_xor_to_a() {
        let mut ctx = setup();
        let mut cpu = CPU::new(&mut ctx.bus, &ctx.opcode_file);
        cpu.a = 0b1110_1011;
        let _ = perform_XOR_to_A(&mut cpu, 0b0010_1111);
        assert!(cpu.f.z() == false);
        assert!(cpu.f.n() == false);
        assert!(cpu.f.h() == false);
        assert!(cpu.f.c() == false);
        assert!(cpu.a == 0b1100_0100);
    }

    #[test]
    fn test_xor_to_a_res0() {
        let mut ctx = setup();
        let mut cpu = CPU::new(&mut ctx.bus, &ctx.opcode_file);
        cpu.a = 0b1110_1011;
        let _ = perform_XOR_to_A(&mut cpu, 0b1110_1011);
        assert!(cpu.f.z() == true);
        assert!(cpu.f.n() == false);
        assert!(cpu.f.h() == false);
        assert!(cpu.f.c() == false);
        assert!(cpu.a == 0);
    }

    #[test]
    fn test_or_to_a() {
        let mut ctx = setup();
        let mut cpu = CPU::new(&mut ctx.bus, &ctx.opcode_file);
        cpu.a = 0b1110_1011;
        let _ = perform_OR_to_A(&mut cpu, 0b0010_1111);
        assert!(cpu.f.z() == false);
        assert!(cpu.f.n() == false);
        assert!(cpu.f.h() == false);
        assert!(cpu.f.c() == false);
        assert!(cpu.a == 0b1110_1111);
    }

    #[test]
    fn test_or_to_a_res0() {
        let mut ctx = setup();
        let mut cpu = CPU::new(&mut ctx.bus, &ctx.opcode_file);
        cpu.a = 0b0000_0000;
        let _ = perform_OR_to_A(&mut cpu, 0b0000_0000);
        assert!(cpu.f.z() == true);
        assert!(cpu.f.n() == false);
        assert!(cpu.f.h() == false);
        assert!(cpu.f.c() == false);
        assert!(cpu.a == 0);
    }

    #[test]
    fn test_cp_to_a_result_0() {
        let mut ctx = setup();
        let mut cpu = CPU::new(&mut ctx.bus, &ctx.opcode_file);
        cpu.a = 0x03;
        let _ = perform_CP_to_A(&mut cpu, 0x03);
        assert!(cpu.f.z() == true);
        assert!(cpu.f.n() == true);
        assert!(cpu.f.h() == false);
        assert!(cpu.f.c() == false);
        assert!(cpu.a == 0x03);
    }

    #[test]
    fn test_cp_to_a_nocarry() {
        let mut ctx = setup();
        let mut cpu = CPU::new(&mut ctx.bus, &ctx.opcode_file);
        cpu.a = 0xFF;
        let _ = perform_CP_to_A(&mut cpu, 0x02);
        assert!(cpu.f.z() == false);
        assert!(cpu.f.n() == true);
        assert!(cpu.f.h() == false);
        assert!(cpu.f.c() == false);
        assert!(cpu.a == 0xFF);
    }

    #[test]
    fn test_cp_to_a_only_halfcarry() {
        let mut ctx = setup();
        let mut cpu = CPU::new(&mut ctx.bus, &ctx.opcode_file);
        cpu.a = 0x11;
        let _ = perform_CP_to_A(&mut cpu, 0x02);
        assert!(cpu.f.z() == false);
        assert!(cpu.f.n() == true);
        assert!(cpu.f.h() == true);
        assert!(cpu.f.c() == false);
        assert!(cpu.a == 0x11);
    }

    #[test]
    fn test_cp_to_a_fullcarry() {
        let mut ctx = setup();
        let mut cpu = CPU::new(&mut ctx.bus, &ctx.opcode_file);
        cpu.a = 0x02;
        let _ = perform_CP_to_A(&mut cpu, 0x03);
        assert!(cpu.f.z() == false);
        assert!(cpu.f.n() == true);
        assert!(cpu.f.h() == true);
        assert!(cpu.f.c() == true);
        assert!(cpu.a == 0x02);
    }

    #[test]
    fn test_rlc_nocarry() {
        let mut ctx = setup();
        let mut cpu = CPU::new(&mut ctx.bus, &ctx.opcode_file);
        let val = 0b0101_0011;
        let result = perform_RLC_on_val(&mut cpu, val);
        assert!(cpu.f.z() == false);
        assert!(cpu.f.n() == false);
        assert!(cpu.f.h() == false);
        assert!(cpu.f.c() == false);
        assert!(result == 0b1010_0110);
    }

    #[test]
    fn test_rlc_withcarry() {
        let mut ctx = setup();
        let mut cpu = CPU::new(&mut ctx.bus, &ctx.opcode_file);
        let val = 0b1101_0011;
        let result = perform_RLC_on_val(&mut cpu, val);
        assert!(cpu.f.z() == false);
        assert!(cpu.f.n() == false);
        assert!(cpu.f.h() == false);
        assert!(cpu.f.c() == true);
        assert!(result == 0b1010_0111);
    }

    #[test]
    fn test_rlc_zero() {
        let mut ctx = setup();
        let mut cpu = CPU::new(&mut ctx.bus, &ctx.opcode_file);
        let val = 0;
        let result = perform_RLC_on_val(&mut cpu, val);
        assert!(cpu.f.z() == true);
        assert!(cpu.f.n() == false);
        assert!(cpu.f.h() == false);
        assert!(cpu.f.c() == false);
        assert!(result == 0);
    }

    #[test]
    fn test_rl_nocarry() {
        let mut ctx = setup();
        let mut cpu = CPU::new(&mut ctx.bus, &ctx.opcode_file);
        let val = 0b0101_0011;
        let result = perform_RL_on_val(&mut cpu, val);
        assert!(cpu.f.z() == false);
        assert!(cpu.f.n() == false);
        assert!(cpu.f.h() == false);
        assert!(cpu.f.c() == false);
        assert!(result == 0b1010_0110);
    }

    #[test]
    fn test_rl_carry_already_set() {
        let mut ctx = setup();
        let mut cpu = CPU::new(&mut ctx.bus, &ctx.opcode_file);
        let val = 0b0101_0011;
        cpu.f.set_c(true);
        let result = perform_RL_on_val(&mut cpu, val);
        assert!(cpu.f.z() == false);
        assert!(cpu.f.n() == false);
        assert!(cpu.f.h() == false);
        assert!(cpu.f.c() == false);
        assert!(result == 0b1010_0111);
    }

    #[test]
    fn test_rl_double_carry() {
        let mut ctx = setup();
        let mut cpu = CPU::new(&mut ctx.bus, &ctx.opcode_file);
        let val = 0b1101_0011;
        cpu.f.set_c(true);
        let result = perform_RL_on_val(&mut cpu, val);
        assert!(cpu.f.z() == false);
        assert!(cpu.f.n() == false);
        assert!(cpu.f.h() == false);
        assert!(cpu.f.c() == true);
        assert!(result == 0b1010_0111);
    }

    #[test]
    fn test_rl_carry_only_after() {
        let mut ctx = setup();
        let mut cpu = CPU::new(&mut ctx.bus, &ctx.opcode_file);
        let val = 0b1101_0011;
        let result = perform_RL_on_val(&mut cpu, val);
        assert!(cpu.f.z() == false);
        assert!(cpu.f.n() == false);
        assert!(cpu.f.h() == false);
        assert!(cpu.f.c() == true);
        assert!(result == 0b1010_0110);
    }

    #[test]
    fn test_rr_nocarry() {
        let mut ctx = setup();
        let mut cpu = CPU::new(&mut ctx.bus, &ctx.opcode_file);
        let val = 0b1101_0010;
        let result = perform_RR_on_val(&mut cpu, val);
        assert!(cpu.f.z() == false);
        assert!(cpu.f.n() == false);
        assert!(cpu.f.h() == false);
        assert!(cpu.f.c() == false);
        assert!(result == 0b0110_1001);
    }

    #[test]
    fn test_rr_carry_already_set() {
        let mut ctx = setup();
        let mut cpu = CPU::new(&mut ctx.bus, &ctx.opcode_file);
        let val = 0b1101_0010;
        cpu.f.set_c(true);
        let result = perform_RR_on_val(&mut cpu, val);
        assert!(cpu.f.z() == false);
        assert!(cpu.f.n() == false);
        assert!(cpu.f.h() == false);
        assert!(cpu.f.c() == false);
        assert!(result == 0b1110_1001);
    }

    #[test]
    fn test_rr_double_carry() {
        let mut ctx = setup();
        let mut cpu = CPU::new(&mut ctx.bus, &ctx.opcode_file);
        let val = 0b1101_0011;
        cpu.f.set_c(true);
        let result = perform_RR_on_val(&mut cpu, val);
        assert!(cpu.f.z() == false);
        assert!(cpu.f.n() == false);
        assert!(cpu.f.h() == false);
        assert!(cpu.f.c() == true);
        assert!(result == 0b1110_1001);
    }

    #[test]
    fn test_rr_carry_only_after() {
        let mut ctx = setup();
        let mut cpu = CPU::new(&mut ctx.bus, &ctx.opcode_file);
        let val = 0b1101_0011;
        let result = perform_RR_on_val(&mut cpu, val);
        assert!(cpu.f.z() == false);
        assert!(cpu.f.n() == false);
        assert!(cpu.f.h() == false);
        assert!(cpu.f.c() == true);
        assert!(result == 0b0110_1001);
    }

    #[test]
    fn test_sla() {
        let mut ctx = setup();
        let mut cpu = CPU::new(&mut ctx.bus, &ctx.opcode_file);
        let val = 0b1101_0011;
        let result = perform_SLA_on_val(&mut cpu, val);
        assert!(cpu.f.z() == false);
        assert!(cpu.f.n() == false);
        assert!(cpu.f.h() == false);
        assert!(cpu.f.c() == true);
        assert!(result == 0b1010_0110);
    }

    #[test]
    fn test_sra() {
        let mut ctx = setup();
        let mut cpu = CPU::new(&mut ctx.bus, &ctx.opcode_file);
        let val = 0b1101_0011;
        let result = perform_SRA_on_val(&mut cpu, val);
        assert!(cpu.f.z() == false);
        assert!(cpu.f.n() == false);
        assert!(cpu.f.h() == false);
        assert!(cpu.f.c() == true);
        assert!(result == 0b1110_1001);
    }

    #[test]
    fn test_srl() {
        let mut ctx = setup();
        let mut cpu = CPU::new(&mut ctx.bus, &ctx.opcode_file);
        let val = 0b1101_0011;
        let result = perform_SRL_on_val(&mut cpu, val);
        assert!(cpu.f.z() == false);
        assert!(cpu.f.n() == false);
        assert!(cpu.f.h() == false);
        assert!(cpu.f.c() == true);
        assert!(result == 0b0110_1001);
    }

    #[test]
    fn test_swap() {
        let mut ctx = setup();
        let mut cpu = CPU::new(&mut ctx.bus, &ctx.opcode_file);
        let val = 0b1001_0011;
        let result = perform_SWAP_on_val(&mut cpu, val);
        assert!(cpu.f.z() == false);
        assert!(cpu.f.n() == false);
        assert!(cpu.f.h() == false);
        assert!(cpu.f.c() == false);
        assert!(result == 0b0011_1001);
    }

    #[test]
    fn test_bit_r8() {
        let mut ctx = setup();
        let mut cpu = CPU::new(&mut ctx.bus, &ctx.opcode_file);
        let val = 0b1001_0011;
        let _ = perform_BIT_on_val(&mut cpu, val, 0);
        assert!(cpu.f.z() == false);
        assert!(cpu.f.n() == false);
        assert!(cpu.f.h() == true);
        assert!(cpu.f.c() == false);
        let _ = perform_BIT_on_val(&mut cpu, val, 1);
        assert!(cpu.f.z() == false);
        assert!(cpu.f.n() == false);
        assert!(cpu.f.h() == true);
        assert!(cpu.f.c() == false);
        let _ = perform_BIT_on_val(&mut cpu, val, 2);
        assert!(cpu.f.z() == true);
        assert!(cpu.f.n() == false);
        assert!(cpu.f.h() == true);
        assert!(cpu.f.c() == false);
    }

    #[test]
    fn test_halfcarry_u16_true() {
        //let mut ctx = setup();
        //let mut cpu = CPU::new(&mut ctx.bus, &ctx.opcode_file);
        let a = 0b0000_1111_1111_1111;
        let b = 0b0000_0000_0000_0001;
        let result = check_add_half_carry_u16_high_byte(a, b);
        assert!(result == true);
    }

    #[test]
    fn test_halfcarry_u16_false() {
        //let mut ctx = setup();
        //let mut cpu = CPU::new(&mut ctx.bus, &ctx.opcode_file);
        let a = 0b0000_0011_1111_1111;
        let b = 0b0001_0000_0000_0001;
        let result = check_add_half_carry_u16_high_byte(a, b);
        assert!(result == false);
    }

    #[test]
    fn test_add_to_hl_u16() {
        let mut ctx = setup();
        let mut cpu = CPU::new(&mut ctx.bus, &ctx.opcode_file);
        cpu.write_hl(0b0000_0011_1111_1111);
        let result = perform_ADD_to_HL_16(&mut cpu, 0b0001_0000_0000_0001);
        assert!(cpu.f.n() == false);
        assert!(cpu.f.h() == false);
        assert!(cpu.f.c() == false);
        assert!(result == 0b0001_0100_0000_0000);
        
    }

    #[test]
    fn test_add_to_hl_u16_fullcarry() {
        let mut ctx = setup();
        let mut cpu = CPU::new(&mut ctx.bus, &ctx.opcode_file);
        cpu.write_hl(0b1111_1111_1111_1111);
        let result = perform_ADD_to_HL_16(&mut cpu, 0b0000_0000_0000_0001);
        assert!(cpu.f.n() == false);
        assert!(cpu.f.h() == true);
        assert!(cpu.f.c() == true);
        assert!(result == 0b0000_0000_0000_0000);
        
    }



}