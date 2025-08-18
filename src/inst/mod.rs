mod raw;
mod ecall;

pub use ecall::*;
pub use raw::*;

#[derive(Debug, Clone, Copy)]
pub enum Inst {
    // R-Type, which opcode is 0x33.
    ADD(RInst),
    SUB(RInst),
    SLL(RInst),
    SLT(RInst),
    SLTU(RInst),
    XOR(RInst),
    SRL(RInst),
    SRA(RInst),
    OR(RInst),
    AND(RInst),

    // Immediate arith, which opcode is 0x13
    ADDI(IInst),
    SLTI(IInst),
    SLTIU(IInst),
    XORI(IInst),
    ORI(IInst),
    ANDI(IInst),
    SLLI(IInst),
    SRLI(IInst),
    SRAI(IInst),

    // opcode is 0x03
    LB(IInst),
    LH(IInst),
    LW(IInst),
    LBU(IInst),
    LHU(IInst),

    // 0x67
    JALR(IInst),

    // 0x23
    SB(SInst),
    SH(SInst),
    SW(SInst),

    // 0x63
    BEQ(BInst),
    BNE(BInst),
    BLT(BInst),
    BGE(BInst),
    BLTU(BInst),
    BGEU(BInst),

    // 0x37
    LUI(UInst),
    // 0x17
    AUIPC(UInst),

    // 0x6F
    JAL(JInst),

    // 0x73
    ECALL,
    EBREAK,

    // 0x73
    // | csr (12 bits) | rs1/uimm | funct3 | rd    | opcode (7 bits) |
    // |---------------|----------|--------|-------|-----------------|
    // | 31-20         | 19-15    | 14-12  | 11-7  | 6-0             |
    CSRRW(IInst), // funct3 == 0b001
    CSRRS(IInst), // funct3 == 0b010
    CSRRC(IInst), // funct3 == 0b011
    CSRRWI(IInst), // funct3 == 0b101
    CSRRSI(IInst), // funct3 == 0b110
    CSRRCI(IInst), // funct3 == 0b111

    // 0x73
    MRET(IInst), // funct3 == 0, imm == 0x302
}

impl From<u32> for Inst {
    fn from(value: u32) -> Self {
        let opcode = take_u32_partial(value, 0, 6);

        match opcode {
            0x33 => {
                let r_inst = RInst::from(value);
                match (r_inst.funct3, r_inst.funct7) {
                    (0b000, 0b0000_000) => Self::ADD(r_inst),
                    (0b000, 0b0100_000) => Self::SUB(r_inst),
                    (0b001, 0b0000_000) => Self::SLL(r_inst),
                    (0b010, 0b0000_000) => Self::SLT(r_inst),
                    (0b011, 0b0000_000) => Self::SLTU(r_inst),
                    (0b100, 0b0000_000) => Self::XOR(r_inst),
                    (0b101, 0b0000_000) => Self::SRL(r_inst),
                    (0b101, 0b0100_000) => Self::SRA(r_inst),
                    (0b110, 0b0000_000) => Self::OR(r_inst),
                    (0b111, 0b0000_000) => Self::AND(r_inst),
                    _ => panic!("Unknown R inst: {r_inst:#?}")
                }
            }
            0x13 => {
                let i_inst = IInst::from(value);
                let bit30 = take_u32_partial(value, 30, 30);
                match (i_inst.funct3, bit30) {
                    (0b000, _) => Self::ADDI(i_inst),
                    (0b010, _) => Self::SLTI(i_inst),
                    (0b011, _) => Self::SLTIU(i_inst),
                    (0b100, _) => Self::XORI(i_inst),
                    (0b110, _) => Self::ORI(i_inst),
                    (0b111, _) => Self::ANDI(i_inst),
                    (0b001, _) => Self::SLLI(i_inst),
                    (0b101, 0) => Self::SRLI(i_inst),
                    (0b101, 1) => Self::SRAI(i_inst),
                    _ => panic!("Unknown I inst: {i_inst:#?}")
                }
            }
            0x03 => {
                let i_inst = IInst::from(value);
                match i_inst.funct3 {
                    0b000 => Self::LB(i_inst),
                    0b001 => Self::LH(i_inst),
                    0b010 => Self::LW(i_inst),
                    0b100 => Self::LBU(i_inst),
                    0b101 => Self::LHU(i_inst),
                    _ => panic!("Unknown I inst: {i_inst:#?}")
                }
            }
            0x67 => {
                let i_inst = IInst::from(value);
                match i_inst.funct3 {
                    0b000 => Self::JALR(i_inst),
                    _ => panic!("Unknown I inst: {i_inst:#?}")
                }
            }
            0x23 => {
                let s_inst = SInst::from(value);
                match s_inst.funct3 {
                    0b000 => Self::SB(s_inst),
                    0b001 => Self::SH(s_inst),
                    0b010 => Self::SW(s_inst),
                    _ => panic!("Unknown S inst: {s_inst:#?}")
                }
            }
            0x63 => {
                let b_inst = BInst::from(value);
                match b_inst.funct3 {
                    0b000 => Self::BEQ(b_inst),
                    0b001 => Self::BNE(b_inst),
                    0b100 => Self::BLT(b_inst),
                    0b101 => Self::BGE(b_inst),
                    0b110 => Self::BLTU(b_inst),
                    0b111 => Self::BGEU(b_inst),
                    _ => panic!("Unknown B inst: {b_inst:#?}")
                }
            }
            0x37 => Self::LUI(UInst::from(value)),
            0x17 => Self::AUIPC(UInst::from(value)),
            0x6F => Self::JAL(JInst::from(value)),
            0x73 => {
                let i_inst = IInst::from(value);
                match (i_inst.funct3, i_inst.imm) {
                    (0x00, 0) => Self::ECALL,
                    (0x00, 1) => Self::EBREAK,
                    (0b001, _) => Self::CSRRW(i_inst),
                    (0b010, _) => Self::CSRRS(i_inst),
                    (0b011, _) => Self::CSRRC(i_inst),
                    (0b101, _) => Self::CSRRWI(i_inst),
                    (0b110, _) => Self::CSRRSI(i_inst),
                    (0b111, _) => Self::CSRRCI(i_inst),
                    (0x00, 0x302) => Self::MRET(i_inst), _ => panic!("Unknown SYSTEM inst: {i_inst:#?}")
                }
            }
            _ => {
                eprintln!("\n--- PANIC DETAILS ---");
                eprintln!("Panic occurred while decoding instruction word.");
                eprintln!("Raw instruction value (hex): {:#010x}", value);
                eprintln!("Parsed opcode (decimal): {}", opcode);
                eprintln!("---------------------\n");
                panic!("Unknown opcode: {opcode}");
            }
        }
    }
}