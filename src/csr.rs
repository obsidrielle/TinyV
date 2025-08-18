#[repr(u32)]
pub enum CSR {
    Mstatus = 0x300,
    Misa = 0x301,
    Mie = 0x304,
    Mtvec = 0x305,
    Mepc = 0x341,
    Mcause = 0x342,
    Mtval = 0x343,
}

impl From<u32> for CSR {
    fn from(value: u32) -> Self {
        match value {
            0x300 => Self::Mstatus,
            0x301 => Self::Misa,
            0x304 => Self::Mie,
            0x305 => Self::Mtvec,
            0x341 => Self::Mepc,
            0x342 => Self::Mcause,
            0x343 => Self::Mtval,
            _ => unreachable!(),
        }
    }
}