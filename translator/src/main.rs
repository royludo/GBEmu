use std::{collections::HashMap, fs::{File, OpenOptions}, io::{BufRead, BufReader, Write}, path::Path};

use opcode_parser::{self, parse_opcode_file, Opcode, OpcodeFile};
use regex::Regex;

#[derive(Debug)]
enum Token {
    OpCode(String),
    Reg(String),
    Imm8(u8),
    Imm16(u16),
    Addr16(u16),
    E8(u8),
    Cond(String)
}

fn main() {
    println!("Hello, world!");
    let opcode_file = parse_opcode_file("opcodes.json");
    let asm_code = file_to_string("test_gbasm.txt");
    println!("{:?}", asm_code);

    let code_line_map = process_opcodes(opcode_file);

    let re_opcode = Regex::new(r"^(\w+)\s?").unwrap();
    let re_args = Regex::new(r"^\w+\s(.+)").unwrap();
    let re_is_pointer = Regex::new(r"\[(\w+)\]").unwrap();

    let mut result_hex_code: Vec<u8> = vec![];
   
    for line in asm_code {
        println!("{}", line);

        let mut tokens: Vec<Token> = vec![];

        if let Some(caps) = re_opcode.captures(&line) {
            let opcode = caps.get(1).unwrap().as_str().to_uppercase();
            println!("Opcode: {}", opcode);
            tokens.push(Token::OpCode(opcode));
        }
        if let Some(caps) = re_args.captures(&line) {
            let arg_string = caps.get(1).unwrap().as_str();
            println!("Args: {}", arg_string);
            for arg in arg_string.split(", ") {
                println!(">> {}", arg);
                let mut pointer_stripped_arg_copy = arg;

                let mut is_pointer = false;
                if let Some(caps) = re_is_pointer.captures(&arg) {
                    is_pointer = true;
                    pointer_stripped_arg_copy = caps.get(1).unwrap().as_str();
                    println!(">> is pointer with value {}", pointer_stripped_arg_copy);
                }


                if let Some(had_prefix) = pointer_stripped_arg_copy.strip_prefix("0x") {
                    println!(">> is HEX: {}", had_prefix);
                    if had_prefix.len() == 2 {
                        let hex_val = u8::from_str_radix(had_prefix, 16).unwrap();
                        println!(">> is hex val: {:#04X}", hex_val);
                        if let Token::OpCode(opcode) = &tokens[0] {
                            if opcode == "JR" {
                                tokens.push(Token::E8(hex_val));
                            }
                            else {
                                tokens.push(Token::Imm8(hex_val));
                            }
                        }
                        
                    }
                    else if had_prefix.len() == 4 {
                        let hex_val = u16::from_str_radix(had_prefix, 16).unwrap();
                        println!(">> is hex val: {:#04X}", hex_val);
                        if is_pointer {
                            tokens.push(Token::Addr16(hex_val));
                        }
                        else {
                            tokens.push(Token::Imm16(hex_val));
                        }
                    }
                    else {
                        panic!("Unrecognized value");
                    }
                    
                }
                else {
                    println!(">> is reg: {}", arg.to_uppercase());
                    match arg.to_uppercase().as_str() {
                        "Z" | "NZ" | "C" | "NC" => tokens.push(Token::Cond(arg.to_uppercase())),
                        x => tokens.push(Token::Reg(x.to_owned()))
                    }
                    
                }
            }
        }


        println!(">>>> Tokens: {:?}", tokens);

        // build generic line from tokens
        let mut code_line = String::new();
        let mut n8_vals: Vec<u8> = vec![];
        let mut n16_vals: Vec<u16> = vec![];
        for token in tokens {
            match token {
                Token::OpCode(opcode_label) => {
                    code_line.push_str(&opcode_label);
                    code_line.push_str(" ");
                },
                Token::Reg(reg_label) => {
                    code_line.push_str(&reg_label);
                    code_line.push_str(", ");
                },
                Token::Cond(c) => {
                    code_line.push_str(&c);
                    code_line.push_str(", ");
                },
                Token::Imm8(val) => {
                    if code_line.starts_with("LDH") {
                        code_line.push_str("[a8], ");
                    }
                    else if code_line.starts_with("ADD SP") {
                        code_line.push_str("e8, ");
                    }
                    else if code_line.starts_with("LD HL, SP+") {
                        code_line.push_str("e8, ");
                    }
                    else if code_line.starts_with("RST") {
                        code_line.push_str(format!("${:02X}, ", val).as_str());
                    }
                    else {
                        code_line.push_str("n8, ");
                    }
                    n8_vals.push(val);
                },
                Token::Imm16(val) => {
                    if code_line.starts_with("JP") || code_line.starts_with("CALL") { // special case for JP imm16 and CALL imm16 direct jump
                        code_line.push_str("a16, ");
                    }
                    else {
                        code_line.push_str("n16, ");
                    }
                    n16_vals.push(val);
                },
                Token::Addr16(val) => {
                    code_line.push_str("[a16], ");
                    n16_vals.push(val);
                },
                Token::E8(val) => {
                    code_line.push_str("e8, ");
                    n8_vals.push(val);
                },
                
            }
        }
        code_line = code_line.trim_end_matches(", ").trim().to_owned();

        println!("Generated line: {:?}", code_line);

        if n8_vals.len() > 1 {
            panic!("Cannot manage more than one imm8 val on a line");
        }
        if n16_vals.len() > 1 {
            panic!("Cannot manage more than one imm16 val on a line");
        }

        if !code_line_map.contains_key(&code_line) {
            panic!("Could not find code line, cannot translate into hex");
        }
        else {
            let hex_opcode = code_line_map.get(&code_line).unwrap();
            result_hex_code.append(&mut hex_opcode.clone());
            if !n8_vals.is_empty() && !code_line.starts_with("RST") {
                result_hex_code.push(n8_vals[0]);
            }
            if !n16_vals.is_empty() {
                let b1 = ((n16_vals[0] & 0xFF00) >> 8) as u8;
                let b2 = (n16_vals[0] & 0x00FF) as u8;
                result_hex_code.push(b2);
                result_hex_code.push(b1);
            }
        }

        println!(">>> Result Hex: {:?}", result_hex_code.iter().map(|e| format!("{:#04X}", e)).collect::<Vec<String>>());
    }

    let mut output_file = OpenOptions::new()
        .create(true)
        .write(true)
        .open("bytecode.gbasm")
        .unwrap();
    output_file.write_all(&result_hex_code).unwrap();
    

}

fn file_to_string(path: impl AsRef<Path>) -> Vec<String> {
    let file = File::open(path).unwrap();
    let bufreader = BufReader::new(file);
    return bufreader.lines().map(|e| e.unwrap()).collect::<Vec<String>>();
}

fn process_opcodes(opcode_file: OpcodeFile) -> HashMap<String, Vec<u8>> {

    let mut map: HashMap<String, Vec<u8>> = HashMap::new();

    fn _generate_bytecode(hexcode: String, opcode: Opcode) -> (String, u8) {
        let label = opcode.mnemonic;
        let mut operand_strings: Vec<String> = vec![];
        for operand in opcode.operands {
            let mut operand_label = if operand.increment.is_some() {
                let mut label = operand.name.to_owned();
                label.push_str("+");
                label
            }
            else if operand.decrement.is_some() {
                let mut label = operand.name.to_owned();
                label.push_str("-");
                label
            }
            else {
                operand.name
            };

            operand_label = if operand.immediate {
                operand_label
            }
            else {
                let mut lbl = String::new();
                lbl.push_str("[");
                lbl.push_str(&operand_label);
                lbl.push_str("]");
                lbl
            };
            operand_strings.push(operand_label);
        }

        let line = if operand_strings.len() == 0 {
            label
        }
        else {
            let tmp = vec![label, operand_strings.join(", ")];
            tmp.join(" ")  
        };

        println!("Line: {} -> {}", line, hexcode);
        let hexval = u8::from_str_radix(hexcode.trim_start_matches("0x"), 16).unwrap();

        return (line, hexval);
    }


    for (hexcode, opcode) in opcode_file.unprefixed {
        //println!("{} -> {:?}", hexcode, opcode);
        let (line, hexval) = _generate_bytecode(hexcode, opcode);
        map.insert(line, vec![hexval]);
    }

    for (hexcode, opcode) in opcode_file.cbprefixed {
        //println!("{} -> {:?}", hexcode, opcode);
        let (line, hexval) = _generate_bytecode(hexcode, opcode);
        map.insert(line, vec![0xCB, hexval]);
    }

    return map;
}