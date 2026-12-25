use std::env;
use std::hint::black_box;
use std::io::{self, Write};
use std::process::ExitCode;
use std::time::Instant;

type Mask = u64;

fn universe(size: u32) -> Result<Mask, String> {
    if size > 63 {
        return Err("Мощность универсума должна быть от 0 до 63".into());
    }
    Ok((1 << size) - 1)
}

fn complement(set: Mask, full: Mask) -> Mask {
    full ^ set
}

fn subset(a: Mask, b: Mask) -> bool {
    a & b == a
}

fn cardinality(set: Mask) -> u32 {
    set.count_ones()
}

fn power_set(set: Mask) -> impl Iterator<Item = Mask> {
    std::iter::successors(Some(set), move |&part| {
        part.checked_sub(1).map(|previous| previous & set)
    })
}

#[derive(Clone, Copy)]
enum Op {
    Union,
    SymmetricDifference,
    Intersection,
    Difference,
}

impl Op {
    fn parse(token: char) -> Option<Self> {
        Some(match token {
            '|' | '∪' => Self::Union,
            '^' | '△' | 'Δ' => Self::SymmetricDifference,
            '&' | '∩' => Self::Intersection,
            '-' | '∖' => Self::Difference,
            _ => return None,
        })
    }

    fn priority(self) -> u8 {
        match self {
            Self::Union => 1,
            Self::SymmetricDifference => 2,
            Self::Intersection | Self::Difference => 3,
        }
    }

    fn eval(self, a: Mask, b: Mask) -> Mask {
        match self {
            Self::Union => a | b,
            Self::SymmetricDifference => a ^ b,
            Self::Intersection => a & b,
            Self::Difference => a & !b,
        }
    }
}

enum Expr {
    Variable(usize),
    Complement(Box<Expr>),
    Binary(Op, Box<Expr>, Box<Expr>),
}

impl Expr {
    fn eval(&self, values: &[Mask], full: Mask) -> Mask {
        match self {
            Self::Variable(index) => values[*index],
            Self::Complement(expr) => complement(expr.eval(values, full), full),
            Self::Binary(op, a, b) => op.eval(a.eval(values, full), b.eval(values, full)),
        }
    }
}

struct Parser<'a, 'b> {
    input: &'a str,
    names: &'b mut Vec<String>,
    offset: usize,
}

impl Parser<'_, '_> {
    fn parse(mut self) -> Result<Expr, String> {
        let expr = self.expression(1)?;
        if self.token().is_some() {
            return Err(self.error("лишний символ после выражения"));
        }
        Ok(expr)
    }

    fn token(&mut self) -> Option<char> {
        let rest = &self.input[self.offset..];
        let trimmed = rest.trim_start();
        self.offset += rest.len() - trimmed.len();
        trimmed.chars().next()
    }

    fn error(&self, message: &str) -> String {
        format!("Позиция {} (байт): {message}", self.offset + 1)
    }

    fn expression(&mut self, minimum: u8) -> Result<Expr, String> {
        let mut left = self.unary()?;
        while let Some(symbol) = self.token() {
            let Some(op) = Op::parse(symbol) else { break };
            let level = op.priority();
            if level < minimum {
                break;
            }
            self.offset += symbol.len_utf8();
            let right = self.expression(level + 1)?;
            left = Expr::Binary(op, Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn unary(&mut self) -> Result<Expr, String> {
        match self.token() {
            Some(symbol @ ('~' | '!' | '¬')) => {
                self.offset += symbol.len_utf8();
                Ok(Expr::Complement(Box::new(self.unary()?)))
            }
            Some('(') => {
                self.offset += 1;
                let expr = self.expression(1)?;
                if self.token() != Some(')') {
                    return Err(self.error("ожидалась закрывающая скобка"));
                }
                self.offset += 1;
                Ok(expr)
            }
            Some(symbol) if symbol.is_ascii_alphabetic() || symbol == '_' => {
                let start = self.offset;
                let rest = &self.input[start..];
                let length = rest
                    .bytes()
                    .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_')
                    .count();
                self.offset += length;
                let name = &rest[..length];
                if let Some(index) = self.names.iter().position(|known| known == name) {
                    Ok(Expr::Variable(index))
                } else {
                    let index = self.names.len();
                    self.names.push(name.to_owned());
                    Ok(Expr::Variable(index))
                }
            }
            _ => Err(self.error("ожидалась переменная, дополнение или открывающая скобка")),
        }
    }
}

struct Report {
    checked: u64,
    witness: Option<Vec<Mask>>,
}

fn enumerate(
    values: &mut [Mask],
    index: usize,
    full: Mask,
    count: &mut u64,
    equal: &impl Fn(&[Mask], Mask) -> bool,
) -> bool {
    if index == values.len() {
        *count += 1;
        return equal(values, full);
    }
    for value in 0..=full {
        values[index] = value;
        if !enumerate(values, index + 1, full, count, equal) {
            return false;
        }
    }
    true
}

fn check(
    variables: usize,
    size: u32,
    fast: bool,
    equal: &impl Fn(&[Mask], Mask) -> bool,
) -> Result<Report, String> {
    let effective_size = if fast { size.min(1) } else { size };
    let full = universe(effective_size)?;
    if effective_size > 0 && variables > (63 / effective_size) as usize {
        return Err("Число наборов превышает диапазон счётчика".into());
    }
    let mut values = vec![0; variables];
    let mut checked = 0;
    let law = enumerate(&mut values, 0, full, &mut checked, equal);
    Ok(Report {
        checked,
        witness: (!law).then_some(values),
    })
}

fn set_text(set: Mask) -> String {
    let elements: Vec<_> = (0..64)
        .filter(|&bit| set & (1 << bit) != 0)
        .map(|bit| bit.to_string())
        .collect();
    format!("{{{}}}", elements.join(","))
}

fn verify(left: &str, right: &str, size: u32, fast: bool) -> Result<(), String> {
    let full = universe(size)?;
    let mut names = Vec::new();
    let a = Parser {
        input: left,
        names: &mut names,
        offset: 0,
    }
    .parse()?;
    let b = Parser {
        input: right,
        names: &mut names,
        offset: 0,
    }
    .parse()?;
    let report = check(names.len(), size, fast, &|values, mask| {
        a.eval(values, mask) == b.eval(values, mask)
    })?;
    let verdict = if report.witness.is_some() {
        "опечатка"
    } else {
        "закон"
    };
    println!("{left} = {right}: {verdict}, проверено {}", report.checked);
    if let Some(values) = report.witness {
        for (name, value) in names.iter().zip(&values) {
            print!("{name} = {}  ", set_text(*value));
        }
        println!(
            "левая = {}  правая = {}",
            set_text(a.eval(&values, full)),
            set_text(b.eval(&values, full))
        );
    }
    Ok(())
}

// Общая для двух переборов проверка заранее подготовленного тождества.
#[inline(never)]
fn factored(a: Mask, b: Mask, c: Mask, d: Mask) -> Mask {
    (a | b) & (c | d)
}

#[inline(never)]
fn expanded(a: Mask, b: Mask, c: Mask, d: Mask) -> Mask {
    (a & c) | (a & d) | (b & c) | (b & d)
}

fn benchmark() -> Result<(), String> {
    let equal = |values: &[Mask], _: Mask| {
        let v = black_box(values);
        factored(v[0], v[1], v[2], v[3]) == expanded(v[0], v[1], v[2], v[3])
    };
    let measure = |size, fast, repetitions: u64, expected| -> Result<f64, String> {
        let start = Instant::now();
        let mut total = 0;
        for _ in 0..repetitions {
            let result = check(4, size, fast, &equal)?;
            if result.witness.is_some() {
                return Err("Неожиданный контрпример в замере".into());
            }
            total += result.checked;
        }
        let seconds = start.elapsed().as_secs_f64() / repetitions as f64;
        if total != repetitions * expected {
            return Err("Неверное число проверок".into());
        }
        Ok(seconds)
    };

    println!("n;старый (мс);новый (мкс);число наборов");
    for size in 1..=8 {
        let expected = 1u64 << (4 * size);
        let old = measure(size, false, ((1 << 20) / expected).max(1), expected)?;
        let new = measure(size, true, 100_000, 16)?;
        println!(
            "{size};{:.4};{:.4};{expected}",
            old * 1_000.0,
            new * 1_000_000.0
        );
        io::stdout().flush().map_err(|error| error.to_string())?;
    }
    Ok(())
}

fn examples() -> Result<(), String> {
    for (left, right) in [
        ("~(A|B)", "~A&~B"),
        ("~(A&B)", "~A|~B"),
        ("A&(B|C)", "(A&B)|(A&C)"),
        ("~~A", "A"),
        ("A-B", "A"),
        ("A^B", "B^A"),
        ("(A-B)-C", "A-(B-C)"),
    ] {
        verify(left, right, 3, false)?;
        verify(left, right, 3, true)?;
    }
    let a = 0b101;
    let b = 0b111;
    let parts: Vec<_> = power_set(a).map(set_text).collect();
    println!(
        "|A| = {}, A ⊆ B: {}, P(A): {}",
        cardinality(a),
        subset(a, b),
        parts.join(" ")
    );
    Ok(())
}

fn run() -> Result<(), String> {
    let arguments: Vec<_> = env::args().skip(1).collect();
    match arguments.as_slice() {
        [] => examples(),
        [mode] if mode == "bench" => benchmark(),
        [mode, size, left, right] if mode == "old" || mode == "fast" => {
            let size = size
                .parse()
                .map_err(|_| "Мощность универсума должна быть целым числом от 0 до 63")?;
            verify(left, right, size, mode == "fast")
        }
        _ => Err("Запуск: task_a [bench | old/fast n 'левое' 'правое']".into()),
    }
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
