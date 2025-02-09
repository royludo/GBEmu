use serde::Deserialize;
use std::{collections::HashMap, fmt::Display, fs::File, io::BufReader, path::Path};

#[allow(dead_code)]
#[derive(Deserialize, Debug, Clone)]
pub struct Operand {
    pub name: String,
    pub bytes: Option<u8>,
    pub immediate: bool,
    pub increment: Option<bool>,
    pub decrement: Option<bool>
}

#[allow(dead_code)]
#[derive(Deserialize, Debug, Clone)]
pub struct Flags {
    #[serde(rename = "Z")]
    pub z: char,
    #[serde(rename = "N")]
    pub n: char,
    #[serde(rename = "H")]
    pub h: char,
    #[serde(rename = "C")]
    pub c: char
}

#[allow(dead_code)]
#[derive(Deserialize, Debug, Clone)]
pub struct Opcode {
    pub mnemonic: String,
    pub bytes: u8,
    pub cycles: Vec<u8>,
    pub operands: Vec<Operand>,
    pub immediate: bool,
    pub flags: Flags,
}

#[allow(dead_code)]
#[derive(Deserialize, Debug)]
pub struct OpcodeFile {
    pub unprefixed: HashMap<String, Opcode>,
    pub cbprefixed: HashMap<String, Opcode>
}


pub fn parse_opcode_file(path: impl AsRef<Path>) -> OpcodeFile {
    let f = File::open(path).unwrap();
    let reader = BufReader::new(f);
    let opcode_file: OpcodeFile = serde_json::from_reader(reader).unwrap();
    return opcode_file;
}

impl Display for Opcode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        return write!(f, "{} {} | {} {} | {} {} {} {}", 
            self.mnemonic, 
            self.operands.iter().map(|e| {
                let string1 = if e.increment.is_some() {
                    format!("{}+", e.name)
                } else if e.decrement.is_some() {
                    format!("{}-", e.name)
                } else {
                    e.name.clone()
                };

                let string2 = if e.immediate {
                    string1
                } else {
                    format!("[{}]", string1)
                };
                string2
            }).collect::<Vec<String>>().join(", "),

            self.bytes, 
            self.cycles.iter().map(|e| e.to_string()).collect::<Vec<String>>().join("/"),
            self.flags.z,
            self.flags.n,
            self.flags.h,
            self.flags.c
        );
    }
}

impl OpcodeFile {
    pub fn hex_to_string(hex: u8) -> String {
        format!("0x{:02X?}", hex)
    }

    pub fn get_unprefixed(&self, hex: u8) -> Opcode {
        let tmp = self.unprefixed.get(&(Self::hex_to_string(hex))).unwrap();
        return tmp.to_owned();
    }

    pub fn get_cbprefixed(&self, hex: u8) -> Opcode {
        let tmp = self.cbprefixed.get(&(Self::hex_to_string(hex))).unwrap();
        return tmp.to_owned();
    }
}