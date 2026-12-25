use std::env;
use std::process::ExitCode;

#[derive(Clone, Copy)]
enum Format {
    R,
    I,
    S,
    B,
}

struct Instruction {
    name: &'static str,
    format: Format,
    opcode: u32,
    funct3: u32,
    funct7: Option<u32>,
    controls: [u32; 5],
}

const fn instruction(
    name: &'static str,
    format: Format,
    opcode: u32,
    funct3: u32,
    funct7: Option<u32>,
    controls: [u32; 5],
) -> Instruction {
    Instruction {
        name,
        format,
        opcode,
        funct3,
        funct7,
        controls,
    }
}

const INSTRUCTIONS: [Instruction; 8] = [
    instruction("ADD", Format::R, 0x33, 0, Some(0x00), [1, 0, 0, 0, 0]),
    instruction("SUB", Format::R, 0x33, 0, Some(0x20), [1, 0, 0, 0, 0]),
    instruction("AND", Format::R, 0x33, 7, Some(0x00), [1, 0, 0, 0, 0]),
    instruction("OR", Format::R, 0x33, 6, Some(0x00), [1, 0, 0, 0, 0]),
    instruction("ADDI", Format::I, 0x13, 0, None, [1, 0, 0, 1, 0]),
    instruction("LW", Format::I, 0x03, 2, None, [1, 1, 0, 1, 0]),
    instruction("SW", Format::S, 0x23, 2, None, [0, 0, 1, 1, 0]),
    instruction("BEQ", Format::B, 0x63, 0, None, [0, 0, 0, 0, 1]),
];
const SIGNALS: [&str; 5] = ["RegWrite", "MemRead", "MemWrite", "ALUSrc", "Branch"];
const LUT_MASKS: [u32; 4] = [0xBBBB, 0x1111, 0x0404, 0x3737];

fn bits(word: u32, high: u32, low: u32) -> u32 {
    (word >> low) & ((1 << (high - low + 1)) - 1)
}

fn signed(raw: u32, width: u32) -> i32 {
    let sign = 1 << (width - 1);
    (raw ^ sign) as i32 - sign as i32
}

fn control_luts(opcode: u32) -> [u32; 5] {
    let address = bits(opcode, 6, 4);
    let [reg_write, mem_read, mem_write, alu_src] =
        LUT_MASKS.map(|mask| bits(mask, address, address));
    [reg_write, mem_read, mem_write, alu_src, bits(opcode, 6, 6)]
}

struct Decoded {
    instruction: &'static Instruction,
    rs1: u32,
    rs2: Option<u32>,
    rd: Option<u32>,
    immediate: Option<i32>,
    signals: [u32; 5],
}

fn decode(word: u32) -> Result<Decoded, String> {
    let opcode = bits(word, 6, 0);
    let funct3 = bits(word, 14, 12);
    let upper = bits(word, 31, 25);
    let instruction = INSTRUCTIONS
        .iter()
        .find(|inst| {
            inst.opcode == opcode && inst.funct3 == funct3 && inst.funct7.is_none_or(|f| f == upper)
        })
        .ok_or("команда вне заданной таблицы")?;
    let rd = bits(word, 11, 7);
    let rs2 = bits(word, 24, 20);
    let (rd, rs2, immediate) = match instruction.format {
        Format::R => (Some(rd), Some(rs2), None),
        Format::I => (Some(rd), None, Some(signed(bits(word, 31, 20), 12))),
        Format::S => (None, Some(rs2), Some(signed((upper << 5) | rd, 12))),
        Format::B => {
            let raw = (bits(word, 31, 31) << 12)
                | (bits(word, 7, 7) << 11)
                | (bits(word, 30, 25) << 5)
                | (bits(word, 11, 8) << 1);
            (None, Some(rs2), Some(signed(raw, 13)))
        }
    };
    Ok(Decoded {
        instruction,
        rs1: bits(word, 19, 15),
        rs2,
        rd,
        immediate,
        signals: control_luts(opcode),
    })
}

fn verify() -> usize {
    let mut count = 0;
    for inst in &INSTRUCTIONS {
        let upper_values = match inst.funct7 {
            Some(upper) => upper..=upper,
            None => 0..=127,
        };
        for upper in upper_values {
            let word = (upper << 25) | (inst.funct3 << 12) | inst.opcode;
            let result = decode(word).expect("допустимое слово");
            assert_eq!(result.instruction.name, inst.name);
            assert_eq!(result.signals, inst.controls);
            count += 1;
        }
    }
    let sample = decode(0x00832283).unwrap();
    assert_eq!(
        (sample.rd, sample.rs1, sample.immediate),
        (Some(5), 6, Some(8))
    );
    assert_eq!(decode(0xFE000EE3).unwrap().immediate, Some(-4));
    assert_eq!(decode(0xFE202E23).unwrap().immediate, Some(-4));
    count
}

fn parse_word(text: &str) -> Result<u32, String> {
    let (digits, radix) =
        if let Some(digits) = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
            (digits, 16)
        } else if let Some(digits) = text.strip_prefix("0b").or_else(|| text.strip_prefix("0B")) {
            (digits, 2)
        } else if let Some(digits) = text.strip_prefix("0o").or_else(|| text.strip_prefix("0O")) {
            (digits, 8)
        } else {
            (text, 10)
        };
    u32::from_str_radix(digits, radix).map_err(|_| format!("некорректное 32-битное слово: {text}"))
}

fn run() -> Result<(), String> {
    let arguments: Vec<_> = env::args().skip(1).collect();
    let text = match arguments.as_slice() {
        [] => "0x00832283",
        [text] if text == "--help" || text == "-h" => {
            println!("task_c [32-битное слово]");
            return Ok(());
        }
        [text] => text,
        _ => return Err("ожидается одно 32-битное слово".into()),
    };
    let count = verify();
    let result = decode(parse_word(text)?)?;
    let inst = result.instruction;
    println!("Сверено {count} допустимых наборов (opcode, funct3, биты 31–25)");
    println!("команда: {}", inst.name);
    let format = match inst.format {
        Format::R => "R",
        Format::I => "I",
        Format::S => "S",
        Format::B => "B",
    };
    println!("формат: {format}");
    println!(
        "opcode: {:07b}\nfunct3: {:03b}\nrs1: {}",
        inst.opcode, inst.funct3, result.rs1
    );
    if let Some(rd) = result.rd {
        println!("rd: {rd}");
    }
    if let Some(rs2) = result.rs2 {
        println!("rs2: {rs2}");
    }
    if let Some(funct7) = inst.funct7 {
        println!("funct7: {funct7:07b}");
    }
    if let Some(immediate) = result.immediate {
        println!("imm: {immediate}");
    }
    for (name, value) in SIGNALS.iter().zip(result.signals) {
        println!("{name}: {value}");
    }
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
