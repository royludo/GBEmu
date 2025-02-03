use std::{fs::File, io::{BufReader, Read}, path::Path};


#[derive(Debug)]
pub struct Cart {
    pub filename: String,
    pub bytes: Vec<u8>
}

impl Cart {
    pub fn load_file(path: impl AsRef<Path>) -> Cart {
        
        let path_string = path.as_ref().to_str().unwrap().to_owned();
        let my_buf = BufReader::new(File::open(path).unwrap());
        let mut byte_file: Vec<u8> = vec![];
        for byte_or_error in my_buf.bytes() {
            let byte = byte_or_error.unwrap();
            byte_file.push(byte);
        }

        return Cart{filename: path_string, bytes: byte_file};
    }
}