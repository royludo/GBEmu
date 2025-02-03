use log::trace;

use crate::cpu::{OpResult, CPU};


pub fn check_add_half_carry(a: u8, b: u8) -> bool {
    return (((a & 0xf) + (b & 0xf)) & 0x10) == 0x10;
}

pub fn check_sub_half_carry(a: u8, b: u8) -> bool {
    return (a & 0xf) < (b & 0xf);
}
 
pub fn perform_ADD_to_A(cpu: &mut CPU, val: u8) -> OpResult {
    let (result, is_overflow) = cpu.a.overflowing_add(val);
    let is_half_carry = check_add_half_carry(cpu.a, val);
    trace!("result: {:#04X} overflow? {}", result, is_overflow);
    cpu.a = result;
    cpu.f.set_z(cpu.a == 0);
    cpu.f.set_n(false);
    cpu.f.set_h(is_half_carry);
    cpu.f.set_c(is_overflow);
    return OpResult::default();
}
 
// ADD and then ADD 1 more if carry is there
pub fn perform_ADC_to_A(cpu: &mut CPU, val: u8) -> OpResult {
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
    return OpResult::default();
}

pub fn perform_SUB_from_A(cpu: &mut CPU, val: u8) -> OpResult {
    let (result, is_overflow) = cpu.a.overflowing_sub(val);
    let is_half_carry = check_sub_half_carry(cpu.a, val);
    trace!("result: {:#04X} overflow? {}", result, is_overflow);
    cpu.a = result;
    cpu.f.set_z(cpu.a == 0);
    cpu.f.set_n(true);
    cpu.f.set_h(is_half_carry);
    cpu.f.set_c(is_overflow);
    return OpResult::default();
}

// SUB and then SUB 1 more if carry is there
pub fn perform_SBC_from_A(cpu: &mut CPU, val: u8) -> OpResult {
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
    return OpResult::default();
}


#[cfg(test)]
mod tests {
    use crate::bus::Bus;
    use opcode_parser::{parse_opcode_file, OpcodeFile};

    use super::*;

   
    struct TestContext {
        opcode_file: OpcodeFile,
        bus: Bus
    }

    fn setup<'a>() -> TestContext {
        let bus = Bus::new();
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



}