use thiserror::Error;

#[derive(Error, Debug)]
pub enum InterruptSignal {
    #[error("Read from address {:#06X}", .0)]
    ReadFromAddress(u16),
    #[error("Write to address {:#06X}", .0)]
    WriteToAddress(u16),
}