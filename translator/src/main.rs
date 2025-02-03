use opcode_parser::{self, parse_opcode_file};


fn main() {
    println!("Hello, world!");
    let opcode_file = parse_opcode_file("opcodes.json");
}
