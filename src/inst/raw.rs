use derive_more::with_trait::From;

pub fn take_u32_partial(value: u32, start: u8, end: u8) -> u32 {
    let len = end - start + 1;
    // avoid overflow
    if len == 32 { return value; }

    let mask = (1 << len) - 1;
    (value >> start) & mask
}

#[cfg(test)]
mod tests {
    use crate::inst::raw::take_u32_partial;

    #[test]
    fn test_take_u32() {
        let num = 0b1111_0000_0000_1111_0000_0000_1111_1111_u32;
        assert_eq!(take_u32_partial(num, 0, 3), 0b1111);
        assert_eq!(take_u32_partial(num, 0, 7), 0b1111_1111);
        assert_eq!(take_u32_partial(num, 8, 11), 0b0000);
        assert_eq!(take_u32_partial(num, 0, 31), num);
    }
}

macro_rules! impl_from_u8_slice {
    ($($t:ty),*) => {
        $(
            impl From<&[u8]> for $t {
                fn from(value: &[u8]) -> Self {
                    assert!(value.len() == 4);
                    Self::from(u32::from_le_bytes([value[0], value[1], value[2], value[3]]))
                }
            }
        )*
    };
}

impl_from_u8_slice! {
    RInst,
    IInst,
    SInst,
    BInst,
    UInst,
    JInst
}

// R-Type (Register-Register) instruction format.
/// Used for operations between two source registers.
/// Format: | funct7 | rs2 | rs1 | funct3 | rd | opcode |
/// Bits:   | 31..25 |24..20|19..15| 14..12 |11..7| 6..0   |
#[derive(Debug, Clone, Copy)]
pub struct RInst {
    pub opcode: u8, // 7 bits
    pub rd: u8,     // 5 bits
    pub funct3: u8, // 3 bits
    pub rs1: u8,    // 5 bits
    pub rs2: u8,    // 5 bits
    pub funct7: u8, // 7 bits
}

/// I-Type (Immediate) instruction format.
/// Used for operations with a 12-bit immediate, including loads.
/// Format: | imm[11:0]      | rs1 | funct3 | rd | opcode |
/// Bits:   | 31..........20 |19..15| 14..12 |11..7| 6..0   |
#[derive(Debug, Clone, Copy)]
pub struct IInst {
    pub opcode: u8,  // 7 bits
    pub rd: u8,      // 5 bits
    pub funct3: u8,  // 3 bits
    pub rs1: u8,     // 5 bits
    pub imm: u16,    // 12 bits
}

/// S-Type (Store) instruction format.
/// Used for storing register data into memory.
/// Format: | imm[11:5] | rs2 | rs1 | funct3 | imm[4:0] | opcode |
/// Bits:   | 31.....25 |24..20|19..15| 14..12 | 11.....7 | 6..0   |
#[derive(Debug, Clone, Copy)]
pub struct SInst {
    pub opcode: u8,  // 7 bits
    pub funct3: u8,  // 3 bits
    pub rs1: u8,     // 5 bits
    pub rs2: u8,     // 5 bits
    pub imm: u16,    // 12 bits, reassembled from imm[11:5] and imm[4:0]
}

/// B-Type (Branch) instruction format.
/// Used for conditional branches.
/// Format: | imm[12|10:5] | rs2 | rs1 | funct3 | imm[4:1|11] | opcode |
/// Bits:   | 31.......25  |24..20|19..15| 14..12 | 11........7 | 6..0   |
#[derive(Debug, Clone, Copy)]
pub struct BInst {
    pub opcode: u8,  // 7 bits
    pub funct3: u8,  // 3 bits
    pub rs1: u8,     // 5 bits
    pub rs2: u8,     // 5 bits
    pub imm: u16,    // 12 bits, reassembled from its scattered parts
}

/// U-Type (Upper Immediate) instruction format.
/// Used to load a 20-bit upper immediate value.
/// Format: | imm[31:12]                         | rd | opcode |
/// Bits:   | 31...............................12|11..7| 6..0   |
#[derive(Debug, Clone, Copy)]
pub struct UInst {
    pub opcode: u8,  // 7 bits
    pub rd: u8,      // 5 bits
    pub imm: u32,    // 20 bits
}

/// J-Type (Jump) instruction format.
/// Used for unconditional jumps (like JAL).
/// Format: | imm[20|10:1|11|19:12]               | rd | opcode |
/// Bits:   | 31...............................12|11..7| 6..0   |
#[derive(Debug, Clone, Copy)]
pub struct JInst {
    pub opcode: u8,  // 7 bits
    pub rd: u8,      // 5 bits
    pub imm: u32,    // 20 bits, reassembled from its scattered parts
}

// 0000 0010 -> 10 -> 1111 1110
pub fn sign_extend_x_to_32(value: u32, x: u8) -> i32 {
    let shifted = (value as i32) << (32 - x);
    shifted >> (32 - x)
}

impl From<u32> for RInst {
    fn from(value: u32) -> Self {
        Self {
            opcode: take_u32_partial(value, 0, 6) as u8,
            rd:     take_u32_partial(value, 7, 11) as u8,
            funct3: take_u32_partial(value, 12, 14) as u8,
            rs1:    take_u32_partial(value, 15, 19) as u8,
            rs2:    take_u32_partial(value, 20, 24) as u8,
            funct7: take_u32_partial(value, 25, 31) as u8,
        }
    }
}

impl From<u32> for IInst {
    fn from(value: u32) -> Self {
        let imm_raw = take_u32_partial(value, 20, 31);
        // note that the immediate number in `IInst` is signed.
        let imm_signed = ((imm_raw as i32) << 20) >> 20;

        Self {
            opcode: take_u32_partial(value, 0, 6) as u8,
            rd:     take_u32_partial(value, 7, 11) as u8,
            funct3: take_u32_partial(value, 12, 14) as u8,
            rs1:    take_u32_partial(value, 15, 19) as u8,
            imm:    imm_signed as u16,
        }
    }
}

impl From<u32> for SInst {
    fn from(value: u32) -> Self {
        let imm_4_0 = take_u32_partial(value, 7, 11);
        let imm_11_5 = take_u32_partial(value, 25, 31);

        let imm_raw = (imm_11_5 << 5) | imm_4_0;

        let imm_signed = ((imm_raw as i32) << 20) >> 20;

        Self {
            opcode: take_u32_partial(value, 0, 6) as u8,
            funct3: take_u32_partial(value, 12, 14) as u8,
            rs1:    take_u32_partial(value, 15, 19) as u8,
            rs2:    take_u32_partial(value, 20, 24) as u8,
            imm:    imm_signed as u16,
        }
    }
}

impl From<u32> for BInst {
    fn from(value: u32) -> Self {
        let imm_11   = take_u32_partial(value, 7, 7);
        let imm_4_1  = take_u32_partial(value, 8, 11);
        let imm_10_5 = take_u32_partial(value, 25, 30);
        let imm_12   = take_u32_partial(value, 31, 31);

        let imm_raw = (imm_12 << 12) | (imm_11 << 11) | (imm_10_5 << 5) | (imm_4_1 << 1);

        let imm_signed = ((imm_raw as i32) << 19) >> 19;

        Self {
            opcode: take_u32_partial(value, 0, 6) as u8,
            funct3: take_u32_partial(value, 12, 14) as u8,
            rs1:    take_u32_partial(value, 15, 19) as u8,
            rs2:    take_u32_partial(value, 20, 24) as u8,
            imm:    imm_signed as u16,
        }
    }
}

impl From<u32> for UInst {
    fn from(value: u32) -> Self {
        let imm_raw = take_u32_partial(value, 12, 31);

        Self {
            opcode: take_u32_partial(value, 0, 6) as u8,
            rd:     take_u32_partial(value, 7, 11) as u8,
            imm:    imm_raw << 12,
        }
    }
}

impl From<u32> for JInst {
    fn from(value: u32) -> Self {
        let imm_19_12 = take_u32_partial(value, 12, 19);
        let imm_11    = take_u32_partial(value, 20, 20);
        let imm_10_1  = take_u32_partial(value, 21, 30);
        let imm_20    = take_u32_partial(value, 31, 31);

        let imm_raw = (imm_20 << 20) | (imm_19_12 << 12) | (imm_11 << 11) | (imm_10_1 << 1);

        // 执行符号位扩展 (从21位扩展)
        let imm_signed = ((imm_raw as i32) << 11) >> 11;

        Self {
            opcode: take_u32_partial(value, 0, 6) as u8,
            rd:     take_u32_partial(value, 7, 11) as u8,
            imm:    imm_signed as u32,
        }
    }
}